//! Genesis III planners shared with the standalone differential tests.

/// Merge adjacent or overlapping watches into the input allocation.
pub(crate) fn join(mut ranges: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    ranges.sort_unstable();
    ranges.dedup_by(|next, previous| {
        if next.0 > previous.1 {
            return false;
        }
        previous.1 = previous.1.max(next.1);
        true
    });
    ranges
}

/// Sparse heap IDs are allocator handles, often aligned. Keep their original
/// least-filled-first positions and resolve collisions by full equality.
pub(crate) struct HeapRanks<'a> {
    ids: &'a [u64],
    slots: [u8; 128],
}

impl<'a> HeapRanks<'a> {
    pub(crate) fn new(ids: &'a [u64]) -> Self {
        assert!(ids.len() <= 64);
        let mut ranks = Self {
            ids,
            slots: [0; 128],
        };
        for (i, &id) in ids.iter().enumerate() {
            let slot = ranks.slot(id);
            if ranks.slots[slot] == 0 {
                ranks.slots[slot] = (i + 1) as u8;
            }
        }
        ranks
    }

    fn slot(&self, id: u64) -> usize {
        let mut slot = (id.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 57) as usize;
        while let Some(index) = self.slots[slot].checked_sub(1) {
            if self.ids[index as usize] == id {
                break;
            }
            slot = (slot + 1) & 127;
        }
        slot
    }

    pub(crate) fn rank(&self, id: u64) -> Option<usize> {
        self.slots[self.slot(id)].checked_sub(1).map(usize::from)
    }
}

/// At most eight builds, so a bounded scan avoids allocating two tree roots.
/// A level change or overlap starts a new interval before the current build.
#[derive(Default)]
pub(crate) struct ShortBuildBatch {
    top: bool,
    len: usize,
    builds: [[u64; 4]; 8],
}

impl ShortBuildBatch {
    pub(crate) fn push(
        &mut self,
        top: bool,
        dest: u64,
        size: u64,
        scratch: u64,
        bytes: u64,
    ) -> bool {
        let end = dest.saturating_add(size.max(1));
        let limit = scratch.saturating_add(bytes.max(1));
        let barrier = self.len != 0
            && (self.top != top
                || self.builds[..self.len]
                    .iter()
                    .any(|&[a, b, c, d]| (dest < b && a < end) || (scratch < d && c < limit)));
        if barrier {
            self.len = 0;
        }
        self.builds[self.len] = [dest, end, scratch, limit];
        self.len += 1;
        self.top = top;
        barrier
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn ranges_match_separate_output() {
        for n in 0..256 {
            let mut ranges: Vec<_> = (0..n)
                .map(|i| {
                    let start = (i * 173 + n) % 1000;
                    (start, start + i % 13)
                })
                .collect();
            ranges.push((u64::MAX - 2, u64::MAX));
            ranges.sort_unstable();
            let mut expected: Vec<(u64, u64)> = Vec::new();
            for &(start, end) in &ranges {
                match expected.last_mut() {
                    Some(last) if start <= last.1 => last.1 = last.1.max(end),
                    _ => expected.push((start, end)),
                }
            }
            ranges.reverse();
            let allocation = ranges.as_ptr();
            let merged = join(ranges);
            assert_eq!(merged.as_ptr(), allocation);
            assert_eq!(merged, expected);
        }
    }

    #[test]
    fn sparse_order_including_duplicates_and_collisions() {
        for n in 0..=64 {
            let ids: Vec<_> = (0..n).map(|i| (i * 31 % 59) << 16).collect();
            let ranks = HeapRanks::new(&ids);
            for id in (0..150).map(|i| i << 16).chain([u64::MAX]) {
                assert_eq!(ranks.rank(id), ids.iter().position(|&key| key == id));
            }
        }
    }

    #[test]
    fn short_builds_match_tree_barriers() {
        let mut seed = 42u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            seed >> 32
        };
        for _ in 0..10000 {
            let mut batch = ShortBuildBatch::default();
            let mut previous = None;
            let mut results = BTreeMap::new();
            let mut temp = BTreeMap::new();
            for _ in 0..8 {
                let top = next() % 5 == 0;
                let a = next() % 64;
                let b = next() % 9;
                let c = next() % 128;
                let d = next() % 13;
                let barrier = previous.is_some_and(|old| old != top)
                    || results
                        .range(..a + b.max(1))
                        .next_back()
                        .is_some_and(|(_, &end)| a < end)
                    || temp
                        .range(..c + d.max(1))
                        .next_back()
                        .is_some_and(|(_, &end)| c < end);
                assert_eq!(batch.push(top, a, b, c, d), barrier);
                if barrier {
                    results.clear();
                    temp.clear();
                }
                results.insert(a, a + b.max(1));
                temp.insert(c, c + d.max(1));
                previous = Some(top);
            }
        }
    }
}
