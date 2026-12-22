//! Input-assembler state on one open host command list.
//!
//! A new frame, a write or a change in the active layout can require a new
//! shadow lookup and upload without changing a single D3D12 view. Compare
//! the resolved views *after* that work. Addresses alone are insufficient:
//! the size and stride (or index format) must match too.

use std::ops::Range;

#[derive(Default)]
pub(crate) struct Inputs<Vertex, Index> {
    vertices: [Vertex; 32],
    // The original recorder always writes a prefix. Shorter writes leave
    // slots above that prefix alone, so they stay known until invalidated.
    known: usize,
    index: Option<Index>,
}

impl<Vertex: Copy + PartialEq, Index: Copy + PartialEq> Inputs<Vertex, Index> {
    pub(crate) fn invalidate(&mut self) {
        self.invalidate_vertices();
        self.index = None;
    }

    pub(crate) fn invalidate_vertices(&mut self) {
        self.known = 0;
    }

    /// The smallest single IASetVertexBuffers range that reproduces the
    /// original prefix write. Include any null slots inside the range.
    #[inline]
    pub(crate) fn vertices(&mut self, next: &[Vertex]) -> Range<usize> {
        let mut start = 0;
        let mut end = next.len();
        while start < end.min(self.known) && self.vertices[start] == next[start] {
            start += 1;
        }
        if end <= self.known {
            while start < end && self.vertices[end - 1] == next[end - 1] {
                end -= 1;
            }
        }
        if start < end {
            self.vertices[start..end].copy_from_slice(&next[start..end]);
            self.known = self.known.max(end);
        }
        start..end
    }

    #[inline]
    pub(crate) fn index_changed(&mut self, next: Index) -> bool {
        self.index.replace(next) != Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // GPU address, byte size and stride or format. Use ordinary values so
    // these tests can also run without a D3D12 device or the Windows SDK.
    type View = (u64, u32, u32);
    type State = Inputs<View, View>;
    const A: View = (0x1000, 1024, 16);
    const B: View = (0x2000, 1024, 16);
    const NULL: View = (0, 0, 0);

    #[test]
    fn changing_layout_preserves_the_tail_and_clears_holes() {
        let mut state = State::default();
        assert_eq!(state.vertices(&[]), 0..0);
        assert_eq!(state.vertices(&[A, A, B]), 0..3);
        assert!(state.vertices(&[A]).is_empty());
        assert_eq!(state.vertices(&[A, NULL, B]), 1..2);
        assert_eq!(state.vertices(&[B, NULL, A]), 0..3);
        assert_eq!(state.vertices(&[B, NULL, A, NULL]), 3..4);
        assert!(state.vertices(&[B, NULL, A, NULL]).is_empty());
    }

    #[test]
    fn compares_all_fields_and_forgets_foreign_or_scratch_bindings() {
        let mut state = State::default();
        for view in [A, B, (B.0, 512, 16), (B.0, 512, 32)] {
            assert_eq!(state.vertices(&[view]), 0..1);
            assert!(state.index_changed(view));
            assert!(state.vertices(&[view]).is_empty());
            assert!(!state.index_changed(view));
        }
        let last = (B.0, 512, 32);
        state.invalidate_vertices();
        assert_eq!(state.vertices(&[last]), 0..1);
        assert!(!state.index_changed(last));
        state.invalidate();
        assert!(state.index_changed(last));
        assert_eq!(state.vertices(&[last]), 0..1);
    }

    #[test]
    fn replay_matches_full_writes_and_counts_commands() {
        let mut state = State::default();
        let mut host = [NULL; 32];
        let mut expected = [A; 32];
        let (mut vertex_calls, mut slots, mut index_calls) = (0, 0, 0);
        // Every refresh revisits both bindings. Only the last stream
        // alternates, once per eight refreshes.
        for refresh in 0..1024 {
            expected[31] = if refresh / 8 % 2 == 0 { A } else { B };
            let range = state.vertices(&expected);
            if !range.is_empty() {
                vertex_calls += 1;
                slots += range.len();
                host[range.clone()].copy_from_slice(&expected[range]);
            }
            index_calls += usize::from(state.index_changed(B));
            assert_eq!(host, expected);
        }
        assert_eq!((vertex_calls, slots, index_calls), (128, 32 + 127, 1));
    }
}
