//! Timestamp storage for the lightweight F9 profiler. A recording epoch
//! begins at the preceding rendered Present. Each list reserves its own
//! indices and keeps the bank alive across submission, fence and readback.
use super::{Stamps, pass_times, stamps};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use windows::Win32::Graphics::Direct3D12::{D3D12_QUERY_TYPE_TIMESTAMP, ID3D12GraphicsCommandList};

const SLOTS: u32 = 4096;
const MAX_BANKS: usize = 32;

#[derive(Default)]
struct Slots(AtomicU32);

impl Slots {
    fn take(&self, count: u32) -> Option<u32> {
        self.0
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
                used.checked_add(count).filter(|&next| next <= SLOTS)
            })
            .ok()
    }
}

struct Bank {
    stamps: Stamps,
    slots: Slots,
}

// SAFETY: GPU and CPU access disjoint indices until the fence for the
// corresponding list has completed. The device objects are free-threaded.
unsafe impl Send for Bank {}
unsafe impl Sync for Bank {}

struct Banks {
    frame: u64,
    active: Option<usize>,
    banks: Vec<Arc<Bank>>,
}

static FRAME: AtomicU64 = AtomicU64::new(1);
static BANKS: Mutex<Banks> = Mutex::new(Banks { frame: 0, active: None, banks: Vec::new() });

pub(super) fn next_frame() {
    FRAME.fetch_add(1, Ordering::Relaxed);
}

fn current() -> Option<Arc<Bank>> {
    let mut pool = BANKS.lock().unwrap_or_else(|e| e.into_inner());
    let frame = FRAME.load(Ordering::Relaxed);
    if pool.frame != frame {
        pool.frame = frame;
        pool.active = pool.banks.iter().position(|bank| Arc::strong_count(bank) == 1);
        if let Some(active) = pool.active {
            // The pool holds the sole reference and serializes acquisition.
            pool.banks[active].slots.0.store(0, Ordering::Relaxed);
        } else if pool.banks.len() < MAX_BANKS {
            if let Some(stamps) = stamps(SLOTS, 1) {
                pool.banks.push(Arc::new(Bank { stamps, slots: Slots::default() }));
                pool.active = Some(pool.banks.len() - 1);
            }
        }
    }
    pool.active.map(|i| Arc::clone(&pool.banks[i]))
}

pub(super) struct Queries {
    bank: Arc<Bank>,
    first: u32,
    marks: Vec<u32>,
}

impl Queries {
    pub(super) fn new() -> Result<Self, pass_times::Dropped> {
        let bank = current().ok_or(pass_times::Dropped::Bank)?;
        // Reserve a close stamp with the first mark. A list that fills the
        // epoch can still resolve every index it wrote.
        let first = bank.slots.take(2).ok_or(pass_times::Dropped::Query)?;
        Ok(Self { bank, first, marks: Vec::new() })
    }

    pub(super) fn mark(&mut self, list: &ID3D12GraphicsCommandList) -> bool {
        let at = if self.marks.is_empty() {
            self.first
        } else {
            let Some(at) = self.bank.slots.take(1) else { return false };
            at
        };
        // SAFETY: the list is open and owns the given query index.
        unsafe { list.EndQuery(&self.bank.stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, at) };
        self.marks.push(at);
        true
    }

    pub(super) fn close(&self, list: &ID3D12GraphicsCommandList) {
        let end = self.first + 1;
        let stamps = &self.bank.stamps;
        // SAFETY: the list owns the close index, and no other list writes
        // the indices in these ranges. Resolve only indices written here.
        unsafe {
            list.EndQuery(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, end);
            let mut first = self.first;
            let mut last = end;
            for &at in self.marks.iter().skip(1) {
                if at != last + 1 {
                    list.ResolveQueryData(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP,
                        first, last - first + 1, &stamps.back, u64::from(first) * 8);
                    first = at;
                }
                last = at;
            }
            list.ResolveQueryData(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP,
                first, last - first + 1, &stamps.back, u64::from(first) * 8);
        }
    }

    pub(super) fn ticks(&self) -> smallvec::SmallVec<[u64; 24]> {
        self.marks.iter().copied().chain(std::iter::once(self.first + 1))
            // SAFETY: called after a successful fence completion. This
            // list owns each index and the bank stays mapped and alive.
            .map(|i| unsafe { self.bank.stamps.at.add(i as usize).read() })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserves_exactly_the_query_heap_capacity() {
        let slots = Slots::default();
        assert_eq!(slots.take(2), Some(0));
        for i in 2..SLOTS {
            assert_eq!(slots.take(1), Some(i));
        }
        assert_eq!(slots.take(1), None);
        assert_eq!(slots.take(2), None);
    }

    #[test]
    fn reservations_are_disjoint_across_recording_threads() {
        let slots = Slots::default();
        let mut spans = std::thread::scope(|scope| {
            (0..8).map(|_| scope.spawn(|| {
                std::iter::from_fn(|| slots.take(2)).collect::<Vec<_>>()
            })).collect::<Vec<_>>().into_iter()
                .flat_map(|job| job.join().unwrap())
                .collect::<Vec<_>>()
        });
        spans.sort_unstable();
        assert!(spans.into_iter().eq((0..SLOTS).step_by(2)));
    }
}
