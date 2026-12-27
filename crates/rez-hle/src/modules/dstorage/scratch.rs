//! Reuse initialized file and inflate buffers (adapted from eyyun's
//! upstream #1544). Archive reads and decoded store hits use the same
//! slot. Both slots together retain at most the old store reader's allowance.

use std::cell::RefCell;
use std::collections::TryReserveError;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub(super) const RETAIN_CAP: usize = 8 << 20;
// Bound idle scratch across workers, as in Leila v2.4. Active requests
// still use the scheduler's staging budget and can allocate on a miss.
const PROCESS_RETAIN_CAP: usize = 64 << 20;
static RETAINED: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy)]
enum Slot {
    Read,
    Intermediate,
}

struct Idle([Vec<u8>; 2]);

impl Idle {
    fn take(&mut self, index: usize) -> Vec<u8> {
        let bytes = std::mem::take(&mut self.0[index]);
        RETAINED.fetch_sub(bytes.capacity(), Relaxed);
        bytes
    }

    fn keep(&mut self, index: usize, bytes: &mut Vec<u8>) {
        let old = self.0[index].capacity();
        let cap = bytes.capacity();
        if cap <= old || cap + self.0[1 - index].capacity() > RETAIN_CAP {
            return;
        }
        if RETAINED.try_update(Relaxed, Relaxed, |used| {
            let next = used + cap - old;
            (next <= PROCESS_RETAIN_CAP).then_some(next)
        }).is_ok() {
            self.0[index] = std::mem::take(bytes);
        }
    }
}

impl Drop for Idle {
    fn drop(&mut self) {
        RETAINED.fetch_sub(self.0.iter().map(Vec::capacity).sum::<usize>(), Relaxed);
    }
}

thread_local! {
    static IDLE: RefCell<Idle> = const { RefCell::new(Idle([Vec::new(), Vec::new()])) };
}

/// A request owns its bytes until its last use, including on decoder replay.
/// The vector keeps its initialized high-water mark. Only the current prefix
/// is visible, and file reads must fill it completely before it can be used.
pub(super) struct Scratch {
    bytes: Vec<u8>,
    len: usize,
    slot: Slot,
}

impl Scratch {
    pub(super) fn read(len: usize) -> Result<Self, TryReserveError> {
        Self::take(Slot::Read, len)
    }

    pub(super) fn intermediate(len: usize) -> Result<Self, TryReserveError> {
        Self::take(Slot::Intermediate, len)
    }

    fn take(slot: Slot, len: usize) -> Result<Self, TryReserveError> {
        let mut bytes = if (1..=RETAIN_CAP).contains(&len) {
            IDLE.with_borrow_mut(|idle| {
                let index = slot as usize;
                if len + idle.0[1 - index].capacity() <= RETAIN_CAP {
                    idle.take(index)
                } else if matches!(slot, Slot::Read) && idle.0[Slot::Intermediate as usize].len() >= len {
                    // A previous two-stage decode may occupy the entire allowance.
                    // Let ordinary reads reuse that idle allocation. A live decode
                    // always owns its bytes and cannot be displaced here.
                    idle.take(Slot::Intermediate as usize)
                } else {
                    Vec::new()
                }
            })
        } else {
            Vec::new()
        };
        if bytes.len() < len {
            bytes.try_reserve_exact(len - bytes.len())?;
            bytes.resize(len, 0);
        }
        Ok(Self { bytes, len, slot })
    }

    pub(super) fn truncate(&mut self, len: usize) {
        self.len = self.len.min(len);
    }
}

impl Deref for Scratch {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

impl DerefMut for Scratch {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.len]
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let cap = self.bytes.capacity();
        if !(1..=RETAIN_CAP).contains(&cap) {
            return;
        }
        let _ = IDLE.try_with(|cell| {
            let Ok(mut idle) = cell.try_borrow_mut() else {
                return;
            };
            idle.keep(self.slot as usize, &mut self.bytes);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_stages_expose_only_their_prefix_and_reuse_initialized_bytes() {
        let mut source = Scratch::read(8192).unwrap();
        source.fill(0x2a);
        let mut packed = Scratch::intermediate(16384).unwrap();
        packed.fill(0x7a);
        packed.truncate(12);
        assert_eq!(&*packed, &[0x7a; 12]);
        assert_eq!(&*source, &[0x2a; 8192]);
        let addresses = (source.as_ptr(), packed.as_ptr());
        drop((source, packed));
        let source = Scratch::read(4).unwrap();
        let packed = Scratch::intermediate(512).unwrap();
        assert_eq!((source.as_ptr(), packed.as_ptr()), addresses);
        assert_eq!(&*source, &[0x2a; 4]);
        assert_eq!(&*packed, &[0x7a; 512]);
    }

    #[test]
    fn a_large_idle_intermediate_becomes_the_read_buffer() {
        let packed = Scratch::intermediate(RETAIN_CAP).unwrap();
        let at = packed.as_ptr();
        drop(packed);
        for _ in 0..3 {
            let source = Scratch::read(1 << 20).unwrap();
            assert_eq!(source.as_ptr(), at);
            assert_eq!(source.len(), 1 << 20);
        }
        IDLE.with_borrow(|idle| assert_eq!(idle.0.iter().map(Vec::capacity).sum::<usize>(), RETAIN_CAP));
    }

    #[test]
    fn two_stages_share_one_retention_limit_and_outliers_leave_warm_storage_intact() {
        let source = Scratch::read(RETAIN_CAP / 2).unwrap();
        let at = source.as_ptr();
        drop(source);
        drop(Scratch::intermediate(RETAIN_CAP / 2).unwrap());
        drop(Scratch::read(RETAIN_CAP / 2 + 1).unwrap());
        drop(Scratch::intermediate(RETAIN_CAP / 2 + 1).unwrap());
        drop(Scratch::read(RETAIN_CAP + 1).unwrap());
        IDLE.with_borrow(|idle| {
            assert!(idle.0.iter().map(Vec::capacity).sum::<usize>() <= RETAIN_CAP)
        });
        assert_eq!(Scratch::read(1).unwrap().as_ptr(), at);
    }

    #[test]
    fn process_cap_limits_idle_workers_and_exiting_threads_return_capacity() {
        const CHILD: &str = "REZ_SCRATCH_BUDGET_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .arg("process_cap_limits_idle_workers_and_exiting_threads_return_capacity")
                .env(CHILD, "1")
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        use std::sync::Barrier;
        const WORKERS: usize = 12;
        let ready = Barrier::new(WORKERS + 1);
        let release = Barrier::new(WORKERS + 1);
        std::thread::scope(|scope| {
            let workers: Vec<_> = (0..WORKERS).map(|_| {
                scope.spawn(|| {
                    drop(Scratch::read(RETAIN_CAP).unwrap());
                    ready.wait();
                    release.wait();
                })
            }).collect();
            ready.wait();
            assert_eq!(RETAINED.load(Relaxed), PROCESS_RETAIN_CAP);
            release.wait();
            for worker in workers {
                worker.join().unwrap();
            }
        });
        assert_eq!(RETAINED.load(Relaxed), 0);
    }

}
