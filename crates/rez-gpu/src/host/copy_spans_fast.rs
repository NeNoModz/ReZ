//! Avoid the overlap sweep for a destination whose sorted uploads are disjoint.
use super::CopySpan;

/// Input is a single destination sorted by start, without empty ranges.
/// Check the entire group before appending so the sweep can handle any overlap.
#[inline]
pub(super) fn append_disjoint(
    buffer: &[(usize, u64, usize, u64)],
    spans: &mut Vec<CopySpan>,
) -> bool {
    if buffer.windows(2).any(|w| w[0].3 > w[1].1) {
        return false;
    }
    spans.extend(buffer.iter().map(|&(_, from, copy, to)| CopySpan { copy, from, to }));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_overlap_leaves_output_untouched() {
        let mut spans = vec![CopySpan { copy: 9, from: 0, to: 1 }];
        assert!(!append_disjoint(&[(1, 0, 4, 2), (1, 2, 3, 7), (1, 6, 1, 8)], &mut spans));
        assert_eq!(spans.len(), 1);
        assert!(append_disjoint(&[(2, 0, 6, 3), (2, 3, 5, 4)], &mut spans));
        assert_eq!(spans.iter().map(|s| s.copy).collect::<Vec<_>>(), [9, 6, 5]);
    }
}
