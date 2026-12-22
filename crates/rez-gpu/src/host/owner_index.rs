//! Read-only projection of the in-air, per-owner write intervals.
//!
//! For a query [from, to), only intervals whose start is strictly less
//! than to can meet it. Of that prefix, the greatest end belonging to an
//! owner other than the query's determines whether any end exceeds from.
//! Two maxima for distinct owners suffice. Owner zero denotes a read-back
//! rather than a host copy and participates like any other owner.

type Interval = (usize, usize, usize); // (owner, start, end)

// The index costs a sort and one prefix construction at publication time.
// Retain the linear representation for small snapshots; this experimental
// cutoff avoids the index's extra space/sort for short scans. Runtime data
// (query/update ratio and snapshot sizes) must justify tuning it.
pub(super) const INDEX_MIN: usize = 32;

pub(super) struct OwnerIndex {
    data: Data,
}

enum Data {
    Linear(Vec<Interval>),
    Indexed(Vec<Prefix>),
}

struct Prefix {
    start: usize,
    best_owner: usize,
    best_end: usize,
    other_end: usize,
}

impl OwnerIndex {
    /// Build from, without reordering or modifying, the canonical ranges.
    pub(super) fn build(by_copy: &[Interval]) -> Self {
        if by_copy.len() < INDEX_MIN {
            return Self { data: Data::Linear(by_copy.to_vec()) };
        }

        let mut sorted = by_copy.to_vec();
        sorted.sort_unstable_by_key(|&(_, start, _)| start);
        let mut prefix = Vec::with_capacity(sorted.len());
        let (mut best_owner, mut best_end) = (sorted[0].0, sorted[0].2);
        // Zero is an absent *end*, not an absent owner. It cannot exceed
        // any query's start, even for zero or reversed query ranges.
        let mut other_end = 0;
        for (owner, start, end) in sorted {
            if owner == best_owner {
                best_end = best_end.max(end);
            } else if end > best_end {
                // The old greatest end is now the greatest from a
                // distinct owner, regardless of who held the runner-up.
                other_end = best_end;
                best_owner = owner;
                best_end = end;
            } else {
                other_end = other_end.max(end);
            }
            prefix.push(Prefix { start, best_owner, best_end, other_end });
        }
        Self { data: Data::Indexed(prefix) }
    }

    /// Exact equivalent of the old predicate, including for caller ranges
    /// with from >= to (the caller's bounding-box fast path is separate).
    pub(super) fn overlaps_other(&self, owner: usize, from: usize, to: usize) -> bool {
        match &self.data {
            Data::Linear(ranges) => ranges.iter().any(|&(o, a, b)| o != owner && a < to && from < b),
            Data::Indexed(prefix) => {
                let at = prefix.partition_point(|p| p.start < to);
                at.checked_sub(1).is_some_and(|i| {
                    let p = &prefix[i];
                    let end = if p.best_owner == owner { p.other_end } else { p.best_end };
                    from < end
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linear(ranges: &[Interval], owner: usize, from: usize, to: usize) -> bool {
        ranges.iter().filter(|&&(_, a, b)| a < to && from < b).any(|&(o, _, _)| o != owner)
    }

    #[test]
    fn exact_other_owner_boundaries() {
        let mut ranges = vec![
            (4, 0, 100),
            (4, 20, 100), // same owner, same maximum
            (4, 30, 90),  // cannot become the distinct runner-up
            (7, 35, 60),
            (0, 40, 70),  // read-back writer, not an absent owner
            (9, 45, 100), // ties the first owner's maximum
            (7, 110, 120),
        ];
        // Force indexed representation as well as covering the small scan.
        for _ in 0..2 {
            let index = OwnerIndex::build(&ranges);
            assert!(!index.overlaps_other(4, 80, 45));
            assert!(index.overlaps_other(4, 80, 46)); // ties at the exact start boundary
            assert!(index.overlaps_other(7, 50, 51));
            assert!(!index.overlaps_other(4, 20, 35));
            assert!(index.overlaps_other(4, 59, 36)); // inverted query, old predicate
            assert!(index.overlaps_other(4, 59, 59)); // zero-width query, old predicate
            assert!(!index.overlaps_other(4, 60, 36)); // end exactly at query start
            assert!(!index.overlaps_other(0, 100, 110)); // gap
            assert!(index.overlaps_other(0, 120 - 1, 120));
            assert!(!index.overlaps_other(7, 119, 120));
            ranges.extend(std::iter::repeat_n((4, 0, 100), INDEX_MIN));
        }
    }

    #[test]
    fn owner_zero_and_extreme_addresses() {
        let ranges = vec![(0, 0, usize::MAX); INDEX_MIN];
        let index = OwnerIndex::build(&ranges);
        assert!(!index.overlaps_other(0, 0, usize::MAX));
        assert!(index.overlaps_other(1, usize::MAX - 1, 1));
        assert!(!index.overlaps_other(1, usize::MAX, usize::MAX));
        assert!(!index.overlaps_other(1, 0, 0));
        assert!(!OwnerIndex::build(&[]).overlaps_other(1, 0, usize::MAX));
    }

    #[test]
    fn seeded_differential_matches_linear_predicate() {
        let mut state = 0xbad5eed_1234_5678u64;
        let mut random = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as usize
        };
        // Vary sizes across the cutoff, include duplicate owners and
        // boundaries, and test zero-width/inverted query ranges too.
        for case in 0..1000 {
            let count = match case % 5 {
                0 => 0,
                1 => INDEX_MIN - 1,
                2 => INDEX_MIN,
                _ => random() % 257,
            };
            let mut ranges = Vec::with_capacity(count);
            for _ in 0..count {
                let owner = random() % 9;
                let start = random() % 256;
                let end = start + (random() % 31) + 1;
                ranges.push((owner, start, end));
            }
            let original = ranges.clone();
            let index = OwnerIndex::build(&ranges);
            assert_eq!(ranges, original);
            for _ in 0..100 {
                let owner = random() % 10;
                let from = random() % 288;
                let to = random() % 288;
                assert_eq!(
                    index.overlaps_other(owner, from, to),
                    linear(&ranges, owner, from, to),
                    "case {case}, query owner={owner} [{from}, {to})"
                );
            }
        }
    }
}
