//! Bounded per-recording-thread memo of confirmed `Deferred::refreshed` entries.
//!
//! This is never an authority for inserting refreshes: a cache miss still
//! takes the deferred lock and consults the set. Call `remember` only after
//! that set confirms membership, using the list id and epoch sampled under
//! the lock. The hit path samples the existing `HostList::refresh_key` before
//! calling `contains`. The recording contract (one thread recording a list
//! at a time) and the refresh key's invalidation on a title copy, deferred
//! title work, or list reset are unchanged. A transfer to another recording
//! thread may miss, but cannot invent a membership there.
//!
//! The tuple is exactly the set's identity: shadow pointer, address, and
//! clipped length with the existing exact-refresh mode bit. A hash selects
//! a slot only; equality always compares the complete identity. Entries are
//! plain integers, not references or additional resource holds.

use std::cell::Cell;

const SLOTS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    list: u64,
    epoch: u64,
    range: (usize, usize, usize),
}

impl Key {
    fn slot(self) -> usize {
        // Addresses and shadow pointers are commonly aligned. Select high
        // bits after mixing rather than truncating those zero low bits.
        let (shadow, address, length) = self.range;
        let mixed = (shadow as u64).rotate_right(4)
            ^ (address as u64).rotate_left(17)
            ^ (length as u64).rotate_left(33)
            ^ self.list.rotate_left(9);
        (mixed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 58) as usize
    }
}

thread_local! {
    static CACHE: [Cell<Option<Key>>; SLOTS] = const { [const { Cell::new(None) }; SLOTS] };
}

#[inline]
pub(super) fn contains(list: u64, epoch: u64, range: (usize, usize, usize)) -> bool {
    let key = Key { list, epoch, range };
    CACHE.with(|cache| cache[key.slot()].get() == Some(key))
}

/// Publish a membership already established by the locked deferred set.
#[inline]
pub(super) fn remember(list: u64, epoch: u64, range: (usize, usize, usize)) {
    let key = Key { list, epoch, range };
    CACHE.with(|cache| cache[key.slot()].set(Some(key)));
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: (usize, usize, usize) = (0x4000, 0x8000, 128);

    #[test]
    fn identity_requires_list_epoch_and_all_range_fields() {
        assert!(!contains(11, 0, A));
        remember(11, 0, A);
        assert!(contains(11, 0, A));
        assert!(!contains(12, 0, A)); // recycled host list with fresh id
        assert!(!contains(11, 1, A)); // deferred title copy or work
        assert!(!contains(11, 0, (A.0 + 1, A.1, A.2)));
        assert!(!contains(11, 0, (A.0, A.1 + 1, A.2)));
        assert!(!contains(11, 0, (A.0, A.1, A.2 + 1)));
        remember(11, 1, A);
        assert!(contains(11, 1, A));
        assert!(!contains(11, 0, A));
    }

    #[test]
    fn exact_and_plain_do_not_alias() {
        // The high length bit is the set's refresh mode discriminator.
        let exact = (A.0, A.1, A.2 | (1usize << (usize::BITS - 1)));
        remember(21, 4, A);
        assert!(!contains(21, 4, exact));
        remember(21, 4, exact);
        assert!(contains(21, 4, exact));
        let plain_key = Key { list: 21, epoch: 4, range: A };
        let exact_key = Key { range: exact, ..plain_key };
        assert_eq!(contains(21, 4, A), plain_key.slot() != exact_key.slot());
    }

    #[test]
    fn colliding_keys_only_evict() {
        let a = Key { list: 31, epoch: 7, range: A };
        let b = (1..4096)
            .map(|i| (A.0, A.1 + i * 16, A.2))
            .find(|&range| Key { range, ..a }.slot() == a.slot())
            .unwrap();
        remember(a.list, a.epoch, A);
        assert!(!contains(a.list, a.epoch, b));
        remember(a.list, a.epoch, b);
        assert!(!contains(a.list, a.epoch, A));
        assert!(contains(a.list, a.epoch, b));
    }

    #[test]
    fn alternating_noncolliding_keys_keep_membership() {
        let a = Key { list: 41, epoch: 8, range: A };
        let b = (1..4096)
            .map(|i| (A.0, A.1 + i * 16, A.2))
            .find(|&range| Key { range, ..a }.slot() != a.slot())
            .unwrap();
        remember(a.list, a.epoch, A);
        remember(a.list, a.epoch, b);
        assert!(contains(a.list, a.epoch, A));
        assert!(contains(a.list, a.epoch, b));
        assert!(contains(a.list, a.epoch, A));
    }

    #[test]
    fn new_recording_thread_starts_cold() {
        remember(51, 9, A);
        std::thread::spawn(|| {
            assert!(!contains(51, 9, A));
            // The receiving thread can fill its own cache after the set
            // has confirmed membership.
            remember(51, 9, (A.0, A.1 + 1, A.2));
        })
        .join()
        .unwrap();
        assert!(contains(51, 9, A));
        assert!(!contains(51, 9, (A.0, A.1 + 1, A.2)));
    }
}
