//! Frame-indexed upload pages for bytes written directly by the CPU.
//! Every list pins its page until its ordinary fence-safe reset or drop.
//! When an older list still holds the next page or it runs out of space,
//! the caller uses its private scratch allocator.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::*};
use windows::Win32::Graphics::Direct3D12::ID3D12Resource;
use windows::core::{Interface, InterfaceRef};

use super::{Host, scratch_buffer};

const PAGES: usize = 4;
const PAGE_BYTES: u64 = 2 << 20;
const RESETTING: u32 = u32::MAX;

static RING: OnceLock<Option<Vec<Page>>> = OnceLock::new();

struct Page {
    buffer: ID3D12Resource,
    // The mapping remains valid while the process owns the buffer.
    data: usize,
    gpu: u64,
    use_state: PageUse,
}

#[derive(Default)]
struct PageUse {
    epoch: AtomicU64,
    leases: AtomicU32,
    cursor: AtomicU64,
}

impl PageUse {
    fn retain(&self, frame: u64) -> bool {
        loop {
            let leases = self.leases.load(Acquire);
            if leases >= RESETTING - 1 {
                return false;
            }
            let epoch = self.epoch.load(Relaxed);
            if epoch == frame {
                if self.leases.compare_exchange_weak(leases, leases + 1, Acquire, Relaxed).is_ok() {
                    if self.epoch.load(Relaxed) == frame {
                        return true;
                    }
                    // Another recording rotated the page before the CAS.
                    self.release();
                    return false;
                }
            } else if leases != 0 || epoch > frame {
                return false;
            } else if self.leases.compare_exchange_weak(0, RESETTING, Acquire, Relaxed).is_ok() {
                let current = self.epoch.load(Relaxed);
                if current > frame {
                    self.leases.store(0, Release);
                    return false;
                }
                if current != frame {
                    self.cursor.store(0, Relaxed);
                    self.epoch.store(frame, Relaxed);
                }
                self.leases.store(1, Release);
                return true;
            }
        }
    }

    fn release(&self) {
        self.leases.fetch_sub(1, Release);
    }

    fn reserve(&self, len: u64, align: u64) -> Option<u64> {
        let len = len.max(1).checked_next_multiple_of(align)?;
        self.cursor.fetch_update(Relaxed, Relaxed, |used| {
            let end = used.checked_next_multiple_of(align)?.checked_add(len)?;
            (end <= PAGE_BYTES).then_some(end)
        }).ok().map(|used| used.next_multiple_of(align))
    }
}

pub(super) fn initialize(host: &Host) {
    if rez_core::switches::var("REZ_UPLOAD_FRAME_RING").as_deref() != Some("1") {
        return;
    }
    let ring = RING.get_or_init(|| {
        (0..PAGES).map(|_| {
            let (buffer, data) = scratch_buffer(host, PAGE_BYTES)?;
            // SAFETY: a live upload buffer. Its Map pointer and GPU address
            // stay valid with the resource held in the page.
            let gpu = unsafe { buffer.GetGPUVirtualAddress() };
            if data.is_null() || gpu == 0 {
                return None;
            }
            Some(Page { buffer, data: data as usize, gpu, use_state: PageUse::default() })
        }).collect()
    });
    tracing::info!(active = ring.is_some(), pages = PAGES, bytes_per_page = PAGE_BYTES,
        "dynamic uploads: frame ring");
}

#[derive(Default)]
pub(super) struct Lease {
    // Zero is unbound. Once bound, one lease keeps a whole page alive for
    // this list's recording, all submissions, and the list reset.
    slot: AtomicU32,
}

pub(super) struct Range {
    pub(super) resource: InterfaceRef<'static, ID3D12Resource>,
    pub(super) offset: u64,
    pub(super) gpu: u64,
    pub(super) data: *mut u8,
}

impl Lease {
    fn page(&self, ring: &'static [Page]) -> Option<&'static Page> {
        let slot = self.slot.load(Acquire);
        if slot != 0 {
            return ring.get(slot as usize - 1);
        }

        let frame = crate::frame::current();
        let index = (frame % PAGES as u64) as usize;
        let page = &ring[index];
        if !page.use_state.retain(frame) {
            return None;
        }
        match self.slot.compare_exchange(0, index as u32 + 1, AcqRel, Acquire) {
            Ok(_) => Some(page),
            Err(other) => {
                page.use_state.release();
                ring.get(other as usize - 1)
            }
        }
    }

    pub(super) fn cut(&self, len: u64, align: u64) -> Option<Range> {
        let ring = RING.get()?.as_ref()?;
        if len > PAGE_BYTES {
            return None;
        }

        let page = self.page(ring)?;
        let offset = page.use_state.reserve(len, align)?;
        // SAFETY: the page's COM object is owned by the static ring, and
        // this allocation's offset and CPU pointer fit its upload buffer.
        let resource = unsafe {
            InterfaceRef::from_raw(std::ptr::NonNull::new_unchecked(page.buffer.as_raw()))
        };
        Some(Range {
            resource,
            offset,
            gpu: page.gpu + offset,
            data: (page.data + offset as usize) as *mut u8,
        })
    }

    pub(super) fn clear(&self) {
        let slot = self.slot.swap(0, AcqRel);
        if slot != 0 && let Some(Some(ring)) = RING.get() {
            ring[slot as usize - 1].use_state.release();
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_list_pins_its_page_across_frame_wrap() {
        let page = PageUse::default();
        assert!(page.retain(3));
        assert_eq!(page.reserve(20, 256), Some(0));
        assert!(page.retain(3));
        assert_eq!(page.reserve(20, 16), Some(256));
        assert!(!page.retain(7));
        page.release();
        assert!(!page.retain(7));
        page.release();
        assert!(page.retain(7));
        assert!(!page.retain(3));
        assert_eq!(page.reserve(PAGE_BYTES - 1, 256), Some(0));
        assert_eq!(page.reserve(1, 256), None);
        page.release();
    }

    #[test]
    fn allocation_is_disjoint_under_parallel_recording() {
        let page = PageUse::default();
        let mut offsets = std::thread::scope(|scope| {
            (0..8).map(|_| scope.spawn(|| {
                assert!(page.retain(4));
                let offsets = (0..64).map(|_| page.reserve(128, 256).unwrap()).collect::<Vec<_>>();
                page.release();
                offsets
            })).collect::<Vec<_>>().into_iter().flat_map(|job| job.join().unwrap()).collect::<Vec<_>>()
        });
        offsets.sort_unstable();
        assert!(offsets.into_iter().eq((0..512).map(|i| i * 256)));
    }
}
