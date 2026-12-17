//! Append-only summaries of contiguous blocks of a frame set's ranges.
//! The range vector remains the source of truth; the summaries may only
//! skip a block of the original insertion-order invalidation scan.

const BLOCK_LEN: usize = 64;

type Range = (u64, u64, u32);

struct Bounds {
    min_from: u64,
    max_to: u64,
}

impl Bounds {
    fn new(from: u64, to: u64) -> Self {
        if from >= to {
            // Do not interpret a malformed range as empty. The original
            // predicate may still match it; scan the whole block instead.
            Self { min_from: 0, max_to: u64::MAX }
        } else {
            Self { min_from: from, max_to: to }
        }
    }

    fn may_meet(&self, start: u64, end: u64) -> bool {
        self.min_from < end && start < self.max_to
    }
}

#[derive(Default)]
pub(super) struct RangeBlocks {
    bounds: Vec<Bounds>,
    recorded: usize,
}

impl RangeBlocks {
    /// Record one append, under the same lock as the ranges. The index
    /// is the vector's length before that append. A gap disables the
    /// summary scan (including for a partially indexed last block).
    pub(super) fn record(&mut self, index: usize, from: u64, to: u64) {
        if index != self.recorded {
            return;
        }
        let bounds = Bounds::new(from, to);
        if index % BLOCK_LEN == 0 {
            self.bounds.push(bounds);
        } else {
            let last = self.bounds.last_mut().unwrap();
            last.min_from = last.min_from.min(bounds.min_from);
            last.max_to = last.max_to.max(bounds.max_to);
        }
        self.recorded += 1;
    }

    pub(super) fn meeting(
        &self,
        ranges: &[Range],
        start: u64,
        end: u64,
        mut visit: impl FnMut(u32),
    ) {
        if self.recorded != ranges.len()
            || self.bounds.len() != ranges.len().div_ceil(BLOCK_LEN)
            || start >= end
        {
            return meeting_linear(ranges, start, end, visit);
        }
        for (block, bounds) in ranges.chunks(BLOCK_LEN).zip(&self.bounds) {
            if bounds.may_meet(start, end) {
                meeting_linear(block, start, end, &mut visit);
            }
        }
    }
}

/// The original predicate, including for malformed ranges and duplicate
/// slots. Both paths visit the exact same matches in the same order.
pub(super) fn meeting_linear(
    ranges: &[Range],
    start: u64,
    end: u64,
    mut visit: impl FnMut(u32),
) {
    for &(from, to, slot) in ranges {
        if from < end && start < to {
            visit(slot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn append(blocks: &mut RangeBlocks, ranges: &mut Vec<Range>, range: Range) {
        blocks.record(ranges.len(), range.0, range.1);
        ranges.push(range);
    }

    fn check(blocks: &RangeBlocks, ranges: &[Range], start: u64, end: u64) {
        // Independent oracle: exact previous predicate and vector order.
        let expected: Vec<_> = ranges
            .iter()
            .filter_map(|&(from, to, slot)| (from < end && start < to).then_some(slot))
            .collect();
        let mut actual = Vec::new();
        blocks.meeting(ranges, start, end, |slot| actual.push(slot));
        assert_eq!(actual, expected, "query {start:#x}..{end:#x} after {} records", ranges.len());
        let mut linear = Vec::new();
        meeting_linear(ranges, start, end, |slot| linear.push(slot));
        assert_eq!(linear, expected);
    }

    #[test]
    fn contiguous_blocks_preserve_order_overlap_duplicates_and_malformed_ranges() {
        let mut blocks = RangeBlocks::default();
        let mut ranges = Vec::new();
        for i in 0..2 * BLOCK_LEN {
            let from = if i < BLOCK_LEN { 1_000 + i as u64 } else { (i % 16) as u64 };
            append(&mut blocks, &mut ranges, (from, from + 12, (i * 71 % 19) as u32));
        }
        assert!(!blocks.bounds[0].may_meet(5, 15));
        assert!(blocks.bounds[1].may_meet(5, 15));
        for range in [
            (5, 10, 3),
            (5, 10, 3),
            (5, 5, 4),
            (8, 2, 6),
            (0, 1, 9),
            (u64::MAX - 1, u64::MAX, 8),
            (u64::MAX, 0, 7),
        ] {
            append(&mut blocks, &mut ranges, range);
            // Check every partial-tail size, and the block of malformed ranges.
            for (start, end) in [(0, 2), (5, 15), (1, 9), (4, 5), (27, 1_000),
                (10, 10), (11, 9), (u64::MAX - 1, u64::MAX), (0, u64::MAX)] {
                check(&blocks, &ranges, start, end);
            }
        }
        assert_eq!((blocks.bounds[2].min_from, blocks.bounds[2].max_to), (0, u64::MAX));
    }

    #[test]
    fn blocks_match_linear_for_incremental_random_ranges() {
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut next = || {
            seed ^= seed >> 12;
            seed ^= seed << 25;
            seed ^= seed >> 27;
            seed.wrapping_mul(0x2545_f491_4f6c_dd1d)
        };
        let mut blocks = RangeBlocks::default();
        let mut ranges = Vec::new();
        for i in 0..1025 {
            let from = next() % 4096;
            let to = if i % 13 == 0 { next() % 4096 } else { from + next() % 128 };
            append(&mut blocks, &mut ranges, (from, to, (next() % 41) as u32));
            for _ in 0..8 {
                let start = next() % 4096;
                let end = start + next() % 256;
                check(&blocks, &ranges, start, end);
            }
        }
    }

    #[test]
    fn reset_and_missing_summary_fall_back_without_retaining_old_bounds() {
        let mut blocks = RangeBlocks::default();
        let mut ranges = Vec::new();
        for _ in 0..BLOCK_LEN {
            append(&mut blocks, &mut ranges, (100, 200, 4));
        }
        append(&mut blocks, &mut ranges, (100, 200, 4));
        // Even a gap inside the last block must fall back to the vector.
        ranges.push((1_000, 2_000, 7));
        append(&mut blocks, &mut ranges, (2_000, 3_000, 9));
        check(&blocks, &ranges, 1_000, 3_000);
        assert_eq!(blocks.recorded, BLOCK_LEN + 1);

        // Ending the frame set discards CPU-only summaries, not the ranges
        // or resource holds. If visited without summaries, use the vector.
        blocks = RangeBlocks::default();
        check(&blocks, &ranges, 1_000, 3_000);
        assert!(blocks.bounds.is_empty());
        assert_eq!(blocks.recorded, 0);

        ranges.clear();
        append(&mut blocks, &mut ranges, (3_000, 4_000, 7));
        assert_eq!(blocks.recorded, 1);
        assert!(!blocks.bounds[0].may_meet(100, 200));
        check(&blocks, &ranges, 100, 200);
        check(&blocks, &ranges, 3_000, 4_000);
    }
}
