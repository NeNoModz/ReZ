//! Upload-side hashes for one card buffer. The dirty byte ranges have
//! already been copied in full. Only the mode-zero hash commands change.
//! Rehashing a clean piece in a gap could hide a shader write.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    pub first: u32,
    pub pieces: u32,
    pub skew: u32,
}

// D3D12 Dispatch X limit. The production buffers are at most 1 GiB
// (16,385 pieces including skew), so even the whole union fits.
const MAX_GROUPS: u32 = 65_535;

/// Emit the six CARD_COMPARE_WIDE constants for each run and return the
/// actual dispatch and piece counts. Called separately per shadow, with
/// ordered, nonempty spans from Shadow::card_run. There is no result
/// index or ticket in mode zero, only the absolute hash index.
#[inline]
pub(crate) fn record(
    size: u32,
    spans: impl IntoIterator<Item = Span>,
    mut dispatch: impl FnMut([u32; 6]),
) -> (u64, u64) {
    let mut spans = spans.into_iter();
    let Some(mut run) = spans.next() else { return (0, 0) };
    let mut counts = (0, 0);
    let mut emit = |s: Span| {
        debug_assert!((1..=MAX_GROUPS).contains(&s.pieces));
        dispatch([s.first, s.skew, size, s.pieces, 0, 0]);
        counts.0 += 1;
        counts.1 += u64::from(s.pieces);
    };
    for next in spans {
        if run.skew == next.skew
            && let Some(offset) = next.first.checked_sub(run.first)
            && offset <= run.pieces
            && let Some(end) = offset.checked_add(next.pieces)
            && end <= MAX_GROUPS
        {
            run.pieces = run.pieces.max(end);
        } else {
            emit(run);
            run = next;
        }
    }
    emit(run);
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: u32 = 65_536;

    fn span(skew: u32, from: u32, to: u32) -> Span {
        let first = (skew + from) / P;
        Span { first, pieces: (skew + to).div_ceil(P) - first, skew }
    }

    #[test]
    fn hash_runs_keep_boundaries_and_limits() {
        let mut commands = Vec::new();
        let mut add = |c| commands.push(c);
        let spans = [
            Span { first: 2, pieces: 4, skew: 1 },
            Span { first: 3, pieces: 1, skew: 1 },
            Span { first: 5, pieces: 2, skew: 1 },
            Span { first: 7, pieces: 1, skew: 1 },
            Span { first: 8, pieces: 1, skew: 15 },
            Span { first: 10, pieces: 1, skew: 15 },
        ];
        assert_eq!(record(12 * P, [], &mut add), (0, 0));
        // Two shadows with the same indices must both get their own hashes.
        for _ in 0..2 {
            assert_eq!(record(12 * P, spans, &mut add), (3, 8));
        }
        let expected = [
            [2, 1, 12 * P, 6, 0, 0],
            [8, 15, 12 * P, 1, 0, 0],
            [10, 15, 12 * P, 1, 0, 0],
        ];
        assert_eq!(commands, expected.repeat(2));
        // Artificially exceed the production size to exercise the guard.
        let large = [
            Span { first: 0, pieces: MAX_GROUPS - 1, skew: 0 },
            Span { first: MAX_GROUPS - 1, pieces: 1, skew: 0 },
            Span { first: MAX_GROUPS, pieces: 1, skew: 0 },
        ];
        assert_eq!(record(u32::MAX, large, |c| assert!(c[3] <= MAX_GROUPS)), (2, 65_536));
    }

    #[test]
    fn hash_runs_match_random_dirty_bytes() {
        let mut seed = 0x4cb4_8db9_u32;
        let mut rand = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for case in 0..20_000 {
            let skew = [0, 1, 15, 16, P - 1, rand() % P][case % 6];
            let size = (1 + rand() % 64) * P;
            let mut ranges = Vec::new();
            let mut expected = [false; 65];
            for _ in 0..rand() % 96 {
                let a = rand() % size;
                let len = if rand() & 1 == 0 { 1 } else { 1 + rand() % (P * 3) };
                let b = (a + len).min(size);
                ranges.push((a, b));
                // The first and last dirty byte define the original
                // inclusive hash indices, independent of run grouping.
                expected[((a + skew) / P) as usize..=((b - 1 + skew) / P) as usize].fill(true);
            }
            ranges.sort_unstable();
            let spans = ranges.into_iter().map(|(a, b)| span(skew, a, b));
            let mut actual = [false; 65];
            let mut last_end = None;
            let (calls, pieces) = record(size, spans, |[first, s, bytes, count, offset, mode]| {
                assert_eq!((s, bytes, offset, mode), (skew, size, 0, 0));
                assert!(last_end.is_none_or(|end| end < first));
                assert!((1..=MAX_GROUPS).contains(&count));
                let end = first + count;
                actual[first as usize..end as usize].fill(true);
                last_end = Some(end);
            });
            assert_eq!(actual, expected, "case {case}, skew {skew}");
            assert_eq!(pieces, expected.iter().filter(|&&b| b).count() as u64);
            assert_eq!(calls, expected.chunk_by(|x, y| x == y).filter(|g| g[0]).count() as u64);
        }
    }

    #[test]
    fn hash_runs_work_model() {
        // Aligned full pieces only. These are logical shader input bytes,
        // independent of cache reuse and driver dispatch costs.
        let model = |name: &str, spans: Vec<Span>, expected| {
            let before = (spans.len() as u64, spans.iter().map(|s| u64::from(s.pieces)).sum::<u64>());
            let after = record(1024 * P, spans, |_| {});
            assert_eq!((before, after), expected);
            println!(
                "mode=0 {name} dispatches {} -> {}, logical read bytes {} -> {}",
                before.0, after.0, before.1 * u64::from(P), after.1 * u64::from(P)
            );
        };
        model("512 isolated bytes", (0..512).map(|i| span(0, i * 128, i * 128 + 1)).collect(), ((512, 512), (1, 1)));
        model("dense upload", vec![span(0, 0, 512 * P)], ((1, 512), (1, 512)));
        model("adjacent pieces", (0..512).map(|i| span(0, i * P, i * P + 1)).collect(), ((512, 512), (1, 512)));
        model("separated pieces", (0..512).map(|i| span(0, i * P * 2, i * P * 2 + 1)).collect(), ((512, 512), (512, 512)));
        println!("CARD_HASH_RUNS_MODEL_OK");
    }
}
