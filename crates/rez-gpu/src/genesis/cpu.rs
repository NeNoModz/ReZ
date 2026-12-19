//! Dependency queries for cuts between title command lists.
//!
//! A refresh may ignore writes by its own copy, but no other writes.
//! At every distinct start address keep the furthest end seen so far and
//! the furthest end belonging to a different owner. This answers both
//! ordinary reads and refreshes with one binary search, even if thousands
//! of writes alias a single address. No commands or source ranges move.

#[derive(Clone, Copy, Default)]
struct Entry {
    start: usize,
    owner: usize,
    end: usize,
    other_end: usize,
}

#[derive(Default)]
pub(crate) struct WriteIndex {
    entries: Vec<Entry>,
}

impl WriteIndex {
    /// Reuse one allocation across cut candidates. Each candidate includes
    /// the entire preceding batch, including lists in earlier groups.
    pub(crate) fn rebuild(&mut self, writes: impl Iterator<Item = (usize, usize, usize)>) {
        self.entries.clear();
        self.entries
            .extend(writes.filter_map(|(owner, start, end)| {
                (start < end).then_some(Entry {
                    start,
                    owner,
                    end,
                    other_end: 0,
                })
            }));
        self.entries.sort_unstable_by_key(|e| e.start);

        // An end of zero cannot overlap any nonempty address range.
        // If a different owner takes the lead, the previous leader
        // automatically becomes the best alternative, even on ties.
        let mut best = Entry::default();
        let mut kept = 0;
        for i in 0..self.entries.len() {
            let write = self.entries[i];
            if write.owner == best.owner {
                best.end = best.end.max(write.end);
            } else if write.end > best.end {
                best.other_end = best.end;
                best.end = write.end;
                best.owner = write.owner;
            } else {
                best.other_end = best.other_end.max(write.end);
            }
            if kept == 0 || best.start != write.start {
                kept += 1;
                best.start = write.start;
            }
            self.entries[kept - 1] = best;
        }
        self.entries.truncate(kept);
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Half-open range. A read-back has owner zero, which is always a
    /// dependency. Only refreshes supply an owner to exclude.
    #[inline]
    pub(crate) fn overlaps(&self, from: usize, to: usize, exclude: Option<usize>) -> bool {
        if from >= to {
            return false;
        }
        let n = self.entries.partition_point(|e| e.start < to);
        if n == 0 {
            return false;
        }
        let best = &self.entries[n - 1];
        if best.owner != 0 && exclude == Some(best.owner) {
            best.other_end > from
        } else {
            best.end > from
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genesis_owner_ties_nested_writes_and_readbacks() {
        let mut index = WriteIndex::default();
        index.rebuild([(7, 1, 100), (7, 1, 99), (8, 4, 90), (0, 3, 10), (9, 8, 100)].into_iter());
        assert!(!index.overlaps(1, 3, Some(7)));
        assert!(index.overlaps(3, 4, Some(7)));
        assert!(index.overlaps(99, 100, Some(7)));
        assert!(index.overlaps(99, 100, Some(9)));
        assert!(!index.overlaps(100, 101, None));
        index.rebuild([(0, usize::MAX - 1, usize::MAX)].into_iter());
        assert!(index.overlaps(usize::MAX - 1, usize::MAX, Some(0)));
        assert!(!index.overlaps(0, 99, None));
        index.rebuild(std::iter::empty());
        assert!(index.is_empty());
        assert!(!index.overlaps(0, usize::MAX, None));
    }

    #[test]
    fn genesis_all_small_interval_pairs_match_direct_overlap() {
        let writes: Vec<_> = (0..3)
            .flat_map(|o| (0..5).flat_map(move |a| (0..5).map(move |b| (o, a, b))))
            .collect();
        let mut index = WriteIndex::default();
        for &left in &writes {
            for &right in &writes {
                let pair = [left, right];
                index.rebuild(pair.into_iter());
                for from in 0..5 {
                    for to in 0..5 {
                        for exclude in [None, Some(1), Some(2)] {
                            let expected = from < to
                                && pair.iter().any(|&(o, a, b)| {
                                    a < b && a < to && from < b && Some(o) != exclude
                                });
                            assert_eq!(
                                index.overlaps(from, to, exclude),
                                expected,
                                "{pair:?} {from}..{to} excluding {exclude:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
