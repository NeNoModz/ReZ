//! Refreshes of host copies that pass over title memory nothing was written in
//! (`REZ_COLD_SKIP=0` disables, `REZ_COLD_SKIP=alt` alternates; on by default).
//!
//! A refresh walks every 64 KiB page of its range and compares the asking the
//! copy last took the page at with the asking that last found it written
//! (`crate::shadow::Shadow::copy_stale`). A large copy that many submissions
//! refresh is walked whole each time, mostly to find nothing.
//!
//! Each journal shard keeps, per 2 MiB chunk (`CHUNK_PAGES` 64 KiB pages,
//! aligned inside each 64 MiB shard), a monotonic mark of its last write note.
//! A copy keeps per chunk the mark seen when a walk of the whole chunk left
//! every page [`fresh`]. While that mark has not moved, no page of the chunk
//! can be stale, so the chunk is skipped in O(1).

use std::collections::BTreeMap;
use std::ops::Range;

/// Pages of a chunk: 2 MiB of 64 KiB pages.
pub(crate) const CHUNK_PAGES: usize = 32;

/// `REZ_COLD_SKIP`: 0 off, 1 on (default), 2 alternating (`alt`).
pub(crate) fn mode() -> u8 {
    static MODE: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        let val = std::env::var("REZ_COLD_SKIP").ok();
        match val.as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref() {
            Some("0" | "false" | "off" | "no") => 0,
            Some("alt") => 2,
            _ => 1,
        }
    })
}

/// Whether a page taken at asking `taken` (0: never) holds its last write,
/// found at asking `write` (0: none).
pub(crate) fn fresh(taken: u64, write: u64) -> bool {
    taken != 0 && write <= taken
}

/// A journal shard's written pages (`page -> asking`) together with per-2 MiB
/// chunk write marks when `REZ_COLD_SKIP` is active.
pub(crate) struct Written {
    pages: BTreeMap<usize, u64>,
    marks: BTreeMap<usize, u64>,
    notes: u64,
    /// Conservative upper bound on the asking of every page in this
    /// shard. Independent of chunk marks: writes may be noted out of
    /// asking order, and writes with cold skip disabled count too.
    max_asking: u64,
}

/// One burst of page notes while the caller holds its journal shard's
/// write guard. Only consecutive marks for the *same* chunk are coalesced:
/// every note still increments the counter and inserts the page immediately.
/// The exclusive borrow prevents even a same-shard marked read until the
/// pending mark is flushed, including on early return/unwind.
pub(crate) struct MarkerBatch<'a> {
    journal: &'a mut Written,
    enabled: bool,
    mark: bool,
    pending: Option<(usize, u64)>,
}

impl MarkerBatch<'_> {
    pub(crate) fn insert(&mut self, page: usize, asking: u64) -> Option<u64> {
        if !self.enabled {
            return self.journal.insert(page, asking);
        }
        self.note(page, asking, self.mark)
    }

    fn note(&mut self, page: usize, asking: u64, mark: bool) -> Option<u64> {
        if !self.enabled || !mark {
            return self.journal.note(page, asking, mark);
        }
        let pending = &mut self.pending;
        self.journal.note_with_mark(page, asking, mark, |marks, chunk, note| {
            if let Some((previous, at)) = *pending
                && previous != chunk
            {
                marks.insert(previous, at);
            }
            *pending = Some((chunk, note));
        })
    }
}

impl Drop for MarkerBatch<'_> {
    fn drop(&mut self) {
        if let Some((chunk, mark)) = self.pending.take() {
            self.journal.marks.insert(chunk, mark);
        }
    }
}

/// Snapshot of the same journal marks as an ordinary marked read, but with
/// tuples from already-verified unchanged chunks omitted. The verification
/// vector used to produce this must also be used by the stale planner.
#[derive(Default)]
pub(crate) struct PrunedWrites {
    pub(crate) written: Vec<(usize, u64)>,
    pub(crate) marks: Vec<(usize, u64)>,
    /// Page ranges of chunks the planner WILL walk (sorted and coalesced).
    pub(crate) kept: Vec<Range<usize>>,
    /// Whether the *unfiltered* read contained any historical write. Needed
    /// to preserve the original written-empty branch before reading subs.
    pub(crate) any_written: bool,
}

fn unchanged(verified: &[u64], at: usize, mark: u64) -> bool {
    verified.get(at).is_some_and(|&v| v != 0 && mark < v)
}

impl Written {
    /// Creates an empty journal shard.
    pub(crate) const fn new() -> Self {
        Written {
            pages: BTreeMap::new(),
            marks: BTreeMap::new(),
            notes: 0,
            max_asking: 0,
        }
    }

    /// Notes `page` found written at `asking`, returning any prior asking.
    pub(crate) fn insert(&mut self, page: usize, asking: u64) -> Option<u64> {
        self.note(page, asking, mode() != 0)
    }

    /// Notes under the caller's existing shard write lock. With the
    /// experiment off, insert takes the original per-page path.
    pub(crate) fn marker_batch(&mut self, enabled: bool) -> MarkerBatch<'_> {
        MarkerBatch {
            journal: self,
            enabled,
            mark: enabled && mode() != 0,
            pending: None,
        }
    }

    /// Clears tracked pages and chunk marks overlapping `[first, last)` in tests.
    #[cfg(test)]
    pub(crate) fn clear_range(&mut self, first: usize, last: usize) {
        if first >= last {
            return;
        }
        let keys: Vec<usize> = self.pages.range(first..last).map(|(&p, _)| p).collect();
        for p in keys {
            self.pages.remove(&p);
        }
        let chunks = first / CHUNK_PAGES..last.div_ceil(CHUNK_PAGES);
        let mark_keys: Vec<usize> = self.marks.range(chunks).map(|(&c, _)| c).collect();
        for c in mark_keys {
            self.marks.remove(&c);
        }
    }

    fn note(&mut self, page: usize, asking: u64, mark: bool) -> Option<u64> {
        self.note_with_mark(page, asking, mark, |marks, chunk, note| {
            marks.insert(chunk, note);
        })
    }

    /// Shared per-page chronology. Only the marks map update may be
    /// deferred, not the per-page asking, high-water bound, counter, or
    /// return of the previous asking.
    fn note_with_mark(
        &mut self,
        page: usize,
        asking: u64,
        mark: bool,
        set_mark: impl FnOnce(&mut BTreeMap<usize, u64>, usize, u64),
    ) -> Option<u64> {
        self.max_asking = self.max_asking.max(asking);
        if mark {
            self.notes += 1;
            set_mark(&mut self.marks, page / CHUNK_PAGES, self.notes);
        }
        self.pages.insert(page, asking)
    }

    /// Whether any page in `[first, last)` has a last-write asking newer
    /// than the caller's. A shard-wide upper bound at or below the asked
    /// value proves there is no such page. Otherwise keep the exact
    /// original range scan: a newer note elsewhere (even in this shard)
    /// cannot make these pages dirty.
    pub(crate) fn has_newer(&self, first: usize, last: usize, last_asked: u64, use_summary: bool) -> bool {
        // Keep BTreeMap's original inverted-range panic; production
        // callers check the interval before obtaining a shard.
        if use_summary && first <= last && self.max_asking <= last_asked {
            return false;
        }
        self.pages.range(first..last).any(|(_, &w)| w > last_asked)
    }

    /// Appends `[first, last)` written `(page, asking)` entries into `out` and,
    /// when `marks` is `Some`, appends the covering `(chunk, mark)` pairs.
    pub(crate) fn extend_noted(
        &self,
        first: usize,
        last: usize,
        marks: Option<&mut Vec<(usize, u64)>>,
        out: &mut Vec<(usize, u64)>,
    ) {
        if let Some(marks) = marks {
            let chunks = first / CHUNK_PAGES..last.div_ceil(CHUNK_PAGES);
            marks.extend(self.marks.range(chunks).map(|(&c, &m)| (c, m)));
        }
        out.extend(self.pages.range(first..last).map(|(&p, &w)| (p, w)));
    }

    /// Like `extend_noted`, called under the very same shard lock, but
    /// materialize page tuples only from chunks the planner would walk.
    /// Chunk indexes are global, including for a shadow starting mid-chunk.
    /// The shard boundaries are aligned to chunk boundaries.
    pub(crate) fn extend_pruned(
        &self,
        first: usize,
        last: usize,
        base_page: usize,
        verified: &[u64],
        out: &mut PrunedWrites,
    ) {
        if first >= last {
            return;
        }
        let mark_start = out.marks.len();
        let chunks = first / CHUNK_PAGES..last.div_ceil(CHUNK_PAGES);
        out.marks.extend(self.marks.range(chunks).map(|(&c, &m)| (c, m)));
        let slice = &out.marks[mark_start..];
        let mut marks = slice.iter().peekable();
        let mut kept_start = None;
        // Preserve the old logical empty check without walking the skipped
        // tuples or relying on an absent mark to imply an absent page.
        if !out.any_written {
            out.any_written = self.pages.range(first..last).next().is_some();
        }
        for span in spans(first, last - 1) {
            let chunk = span.start / CHUNK_PAGES;
            let mark = if marks.peek().is_some_and(|m| m.0 == chunk) {
                marks.next().unwrap().1
            } else {
                0
            };
            let at = chunk.saturating_sub(base_page / CHUNK_PAGES);
            if unchanged(verified, at, mark) {
                if let Some(lo) = kept_start.take() {
                    append_kept(&self.pages, lo..span.start, &mut out.written, &mut out.kept);
                }
            } else {
                kept_start.get_or_insert(span.start);
            }
        }
        if let Some(lo) = kept_start {
            append_kept(&self.pages, lo..last, &mut out.written, &mut out.kept);
        }
    }
}

fn append_kept(
    pages: &BTreeMap<usize, u64>,
    range: Range<usize>,
    written: &mut Vec<(usize, u64)>,
    kept: &mut Vec<Range<usize>>,
) {
    written.extend(pages.range(range.clone()).map(|(&p, &w)| (p, w)));
    if let Some(prev) = kept.last_mut()
        && prev.end == range.start
    {
        prev.end = range.end;
    } else {
        kept.push(range);
    }
}

impl std::ops::Deref for Written {
    type Target = BTreeMap<usize, u64>;

    fn deref(&self) -> &Self::Target {
        &self.pages
    }
}

/// Pages `[first, last]` split at 2 MiB chunk boundaries.
pub(crate) fn spans(first: usize, last: usize) -> impl Iterator<Item = Range<usize>> {
    (first / CHUNK_PAGES..=last / CHUNK_PAGES).map(move |chunk| {
        (chunk * CHUNK_PAGES).max(first)..((chunk + 1) * CHUNK_PAGES).min(last + 1)
    })
}

/// Per-chunk verification cursor for a single `copy_stale` pass.
pub(crate) struct Chunks<'a> {
    pages: Range<usize>,
    verified: &'a mut Vec<u64>,
    marks: &'a [(usize, u64)],
}

impl<'a> Chunks<'a> {
    /// Initializes a chunk cursor over `pages` using `verified` and journal `marks`.
    pub(crate) fn new(
        verified: &'a mut Vec<u64>,
        pages: Range<usize>,
        marks: &'a [(usize, u64)],
    ) -> Self {
        let count = pages
            .end
            .div_ceil(CHUNK_PAGES)
            .saturating_sub(pages.start / CHUNK_PAGES);
        verified.resize(count, 0);
        Chunks {
            pages,
            verified,
            marks,
        }
    }

    fn of(&self, page: usize) -> (usize, u64) {
        let chunk = page / CHUNK_PAGES;
        let mark = self
            .marks
            .binary_search_by_key(&chunk, |m| m.0)
            .map_or(0, |i| self.marks[i].1);
        (chunk.saturating_sub(self.pages.start / CHUNK_PAGES), mark)
    }

    /// True if every page of `span` was verified fresh and its chunk mark has
    /// not advanced since.
    pub(crate) fn unchanged(&self, span: &Range<usize>) -> bool {
        let (at, mark) = self.of(span.start);
        unchanged(self.verified, at, mark)
    }

    /// Records completion of `span`: stores `mark + 1` if all pages in the
    /// copy's slice of this chunk were walked and left fresh.
    pub(crate) fn walked(&mut self, span: &Range<usize>, all_fresh: bool) {
        let chunk = span.start / CHUNK_PAGES;
        let whole = span.start <= (chunk * CHUNK_PAGES).max(self.pages.start)
            && span.end >= ((chunk + 1) * CHUNK_PAGES).min(self.pages.end);
        if all_fresh && whole {
            let (at, mark) = self.of(span.start);
            if let Some(slot) = self.verified.get_mut(at) {
                *slot = mark + 1;
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    struct Rig {
        pages: Range<usize>,
        copied: Vec<u64>,
        verified: Vec<u64>,
        written: Written,
        asked: u64,
    }

    type Walk = (Vec<Range<usize>>, usize);

    impl Rig {
        fn new(base: usize, pages: usize) -> Self {
            Rig {
                pages: base..base + pages,
                copied: vec![0; pages],
                verified: Vec::new(),
                written: Written::new(),
                asked: 0,
            }
        }

        fn ask(&mut self) -> u64 {
            self.asked += 1;
            self.asked
        }

        fn write(&mut self, page: usize) {
            let asking = self.ask();
            self.written.note(page, asking, true);
        }

        fn refresh(&mut self, first: usize, last: usize, skip: bool) -> Walk {
            let now = self.ask();
            self.refresh_at(now, first, last, skip, |_| true)
        }

        fn refresh_at(
            &mut self,
            now: u64,
            first: usize,
            last: usize,
            skip: bool,
            whole: impl Fn(usize) -> bool,
        ) -> Walk {
            let mut marks = Vec::new();
            let mut noted = Vec::new();
            self.written
                .extend_noted(first, last + 1, skip.then_some(&mut marks), &mut noted);
            let written: BTreeMap<_, _> = noted.into_iter().collect();
            let mut chunks =
                skip.then(|| Chunks::new(&mut self.verified, self.pages.clone(), &marks));
            let (mut runs, mut run, mut passed) = (Vec::new(), None, 0);
            for span in spans(first, last) {
                if chunks.as_ref().is_some_and(|c| c.unchanged(&span)) {
                    runs.extend(run.take().map(|a| a..span.start));
                    passed += span.len();
                    continue;
                }
                let mut all_fresh = true;
                for page in span.clone() {
                    let write = written.get(&page).copied().unwrap_or(0);
                    let at = &mut self.copied[page - self.pages.start];
                    if !fresh(*at, write) {
                        if whole(page) {
                            *at = now;
                        }
                        all_fresh &= fresh(*at, write);
                        run.get_or_insert(page);
                    } else {
                        runs.extend(run.take().map(|a| a..page));
                    }
                }
                if let Some(chunks) = chunks.as_mut() {
                    chunks.walked(&span, all_fresh);
                }
            }
            runs.extend(run.map(|a| a..last + 1));
            (runs, passed)
        }
    }

    #[test]
    fn journal_clean_summary_bounds_out_of_order_replacement_and_partial_clear() {
        let mut j = Written::new();
        assert!(!j.has_newer(0, 128, 0, true));
        // A high asking must remain in the upper bound after an older note
        // to another page, even if the latter was made with marks disabled.
        j.note(31, 100, false);
        j.note(32, 7, true);
        assert_eq!(j.max_asking, 100);
        assert!(j.has_newer(31, 32, 99, true));
        assert!(!j.has_newer(31, 32, 100, true));
        assert!(!j.has_newer(32, 33, 7, true));
        assert!(j.has_newer(32, 33, 6, true));
        assert!(!j.has_newer(31, 31, 0, true));

        // A replacement is authoritative, not max(old page, new asking).
        // Only the shard upper bound remains conservatively high.
        assert_eq!(j.note(31, 5, false), Some(100));
        assert_eq!(j.max_asking, 100);
        assert!(!j.has_newer(31, 33, 7, true));
        j.note(33, 200, false);
        j.clear_range(33, 34);
        assert_eq!(j.max_asking, 200);
        assert!(!j.has_newer(31, 34, 7, true));
        assert!(j.has_newer(31, 34, 6, true));
        assert!(!j.has_newer(31, 34, u64::MAX, true));
        assert!(std::panic::catch_unwind(|| j.has_newer(33, 32, u64::MAX, false)).is_err());
        assert!(std::panic::catch_unwind(|| j.has_newer(33, 32, u64::MAX, true)).is_err());
    }

    #[test]
    fn journal_clean_summary_randomized_matches_exact_scan() {
        let mut j = Written::new();
        let mut oracle = BTreeMap::<usize, u64>::new();
        let mut seed = 0x85e9a74019u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut high = 0u64;
        let mut notes = 0u64;
        for step in 0..10_000 {
            let page = next() as usize % 512;
            if step % 5 == 0 {
                let end = page + next() as usize % 64;
                j.clear_range(page, end);
                oracle.retain(|&p, _| p < page || p >= end);
            } else {
                let asking = next() % 4096; // deliberately not timestamp order
                let mark = step % 2 == 0; // include cold-skip-disabled notes
                assert_eq!(j.note(page, asking, mark), oracle.insert(page, asking));
                notes += u64::from(mark);
                high = high.max(asking);
            }
            assert_eq!(j.max_asking, high);
            assert_eq!(j.notes, notes);
            for _ in 0..4 {
                let lo = next() as usize % 576;
                let hi = lo + next() as usize % 96;
                for asking in [0, next() % 4096, high.saturating_sub(1), high, u64::MAX] {
                    let expected = oracle.range(lo..hi).any(|(_, &w)| w > asking);
                    assert_eq!(j.has_newer(lo, hi, asking, false), expected);
                    assert_eq!(j.has_newer(lo, hi, asking, true), expected);
                }
            }
        }
        j.clear_range(0, 512);
        assert!(!j.has_newer(0, 512, 0, true));
        assert_eq!(j.max_asking, high);
    }

    fn check_marker_batch_journals(base: &Written, batched: &Written) {
        assert_eq!(base.pages, batched.pages);
        assert_eq!(base.marks, batched.marks);
        assert_eq!(base.notes, batched.notes);
        assert_eq!(base.max_asking, batched.max_asking);
    }

    #[test]
    fn journal_marker_batch_coalesces_marks_not_notes_and_flushes_before_read() {
        let mut base = Written::new();
        let mut batched = Written::new();
        {
            let mut batch = batched.marker_batch(true);
            for (p, asking, mark) in [(3, 10, true), (3, 10, true), (5, 8, true)] {
                assert_eq!(batch.note(p, asking, mark), base.note(p, asking, mark));
            }
            // Three ordinary notes; no marks-map insert is needed yet.
            assert_eq!(batch.journal.notes, 3);
            assert_eq!(batch.pending, Some((0, 3)));
            assert!(batch.journal.marks.is_empty());
            for (p, asking, mark) in [
                (CHUNK_PAGES + 3, 20, true),
                (2 * CHUNK_PAGES, 40, false),
                (CHUNK_PAGES + 1, 3, true),
            ] {
                assert_eq!(batch.note(p, asking, mark), base.note(p, asking, mark));
            }
            assert_eq!(batch.journal.marks.get(&0), Some(&3));
            assert_eq!(batch.pending, Some((1, 5)));
            assert_eq!(batch.journal.max_asking, 40); // independent of marks
            // A prior chunk can reappear (no sorting or merging notes).
            assert_eq!(batch.note(3, 12, true), base.note(3, 12, true));
            assert_eq!(batch.journal.marks.get(&1), Some(&5));
            assert_eq!(batch.pending, Some((0, 6)));
        }
        // Out-of-order asking, same-page replacement, disabled note and
        // repeated chunks all yield exactly the ordinary journal.
        check_marker_batch_journals(&base, &batched);
        let (mut a, mut am, mut b, mut bm) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        base.extend_noted(0, 3 * CHUNK_PAGES, Some(&mut am), &mut a);
        batched.extend_noted(0, 3 * CHUNK_PAGES, Some(&mut bm), &mut b);
        assert_eq!(a, b);
        assert_eq!(am, bm);
        assert_eq!(bm, vec![(0, 6), (1, 5)]);
    }

    #[test]
    fn journal_marker_batch_flushes_on_unwind_and_disabled_mode_never_marks() {
        let mut base = Written::new();
        let mut batched = Written::new();
        base.note(1, 7, true);
        base.note(1, 8, true);
        base.note(2, 3, false);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut batch = batched.marker_batch(true);
            batch.note(1, 7, true);
            batch.note(1, 8, true);
            batch.note(2, 3, false);
            panic!("unwind while last chunk is pending");
        }));
        assert!(result.is_err());
        check_marker_batch_journals(&base, &batched);
        // The flag-off path still writes each mark immediately.
        {
            let mut batch = batched.marker_batch(false);
            assert_eq!(batch.note(2, 11, true), base.note(2, 11, true));
            assert_eq!(batch.journal.marks, base.marks);
            assert_eq!(batch.pending, None);
        }
        check_marker_batch_journals(&base, &batched);
        // Cold skip off means no marks/counter even with marker batching on.
        let mut unmarked = Written::new();
        {
            let mut batch = unmarked.marker_batch(true);
            assert_eq!(batch.note(0, 2, false), None);
            assert_eq!(batch.note(0, 1, false), Some(2));
            assert_eq!(batch.pending, None);
        }
        assert!(unmarked.marks.is_empty());
        assert_eq!(unmarked.notes, 0);
        assert_eq!(unmarked.max_asking, 2);
        assert_eq!(unmarked.pages.get(&0), Some(&1));
    }

    #[test]
    fn journal_marker_batch_randomized_matches_each_insert_and_marked_read() {
        let mut base = Written::new();
        let mut batched = Written::new();
        let mut seed = 0x5417a2da81u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for burst in 0..2000 {
            if burst % 7 == 0 {
                let lo = next() as usize % 512;
                let hi = lo + next() as usize % 64;
                base.clear_range(lo, hi);
                batched.clear_range(lo, hi);
            }
            {
                let mut batch = batched.marker_batch(burst % 3 != 0);
                let count = next() as usize % 64; // including empty bursts
                let mut chunk = next() as usize % 16;
                for i in 0..count {
                    if i % 7 == 0 { chunk = next() as usize % 16; }
                    let p = chunk * CHUNK_PAGES + next() as usize % CHUNK_PAGES;
                    let asking = next() % 128;
                    let mark = i % 5 != 0;
                    assert_eq!(batch.note(p, asking, mark), base.note(p, asking, mark));
                    assert_eq!(batch.journal.notes, base.notes);
                    assert_eq!(batch.journal.max_asking, base.max_asking);
                }
            }
            check_marker_batch_journals(&base, &batched);
            let lo = next() as usize % 512;
            let hi = lo + next() as usize % 128;
            let (mut a, mut am, mut b, mut bm) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            base.extend_noted(lo, hi, Some(&mut am), &mut a);
            batched.extend_noted(lo, hi, Some(&mut bm), &mut b);
            assert_eq!(a, b);
            assert_eq!(am, bm);
        }
    }

    #[test]
    fn spans_are_cut_where_chunks_begin() {
        assert_eq!(spans(5, 5).collect::<Vec<_>>(), [5..6]);
        assert_eq!(
            spans(31, 64).collect::<Vec<_>>(),
            [31..32, 32..64, 64..65]
        );
    }

    #[test]
    fn the_first_walk_takes_all_and_the_next_passes_over_all() {
        let mut r = Rig::new(40, 100);
        assert_eq!(r.refresh(40, 139, true), (vec![40..140], 0));
        assert_eq!(r.refresh(40, 139, true), (vec![], 100));
    }

    #[test]
    fn a_write_has_its_chunk_walked_and_no_other() {
        let mut r = Rig::new(0, 128);
        r.refresh(0, 127, true);
        r.write(70);
        assert_eq!(r.refresh(0, 127, true), (vec![70..71], 96));
        assert_eq!(r.refresh(0, 127, true), (vec![], 128));
    }

    #[test]
    fn a_chunk_walked_in_part_is_not_remembered() {
        let mut r = Rig::new(0, 64);
        r.refresh(0, 39, true);
        assert_eq!(r.refresh(0, 63, true), (vec![40..64], 32));
    }

    #[test]
    fn a_page_taken_in_part_keeps_its_chunk_walked() {
        let mut r = Rig::new(0, 32);
        let now = r.ask();
        r.refresh_at(now, 0, 31, true, |p| p != 5);
        assert_eq!(r.refresh(0, 31, true), (vec![5..6], 0));
    }

    #[test]
    fn a_write_numbered_after_the_standing_asking_keeps_its_chunk_walked() {
        let mut r = Rig::new(0, 32);
        r.refresh(0, 31, true);
        let standing = r.ask();
        r.write(3);
        for _ in 0..2 {
            assert_eq!(
                r.refresh_at(standing, 0, 31, true, |_| true),
                (vec![3..4], 0)
            );
        }
        assert_eq!(r.refresh(0, 31, true), (vec![3..4], 0));
        assert_eq!(r.refresh(0, 31, true), (vec![], 32));
    }

    #[test]
    fn a_passed_over_chunk_ends_a_run_where_it_starts() {
        let mut r = Rig::new(0, 96);
        r.refresh(32, 63, true);
        assert_eq!(r.refresh(0, 95, true), (vec![0..32, 64..96], 32));
    }

    #[test]
    fn the_same_runs_with_and_without_the_skip() {
        let (mut on, mut off) = (Rig::new(17, 300), Rig::new(17, 300));
        let mut x: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = move |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n as u64) as usize
        };
        let (mut standing, mut passed) = (None, 0);
        for _ in 0..20_000 {
            match next(8) {
                0 | 1 => {
                    let p = 17 + next(300);
                    on.write(p);
                    off.write(p);
                }
                2 => {
                    let asking = on.ask();
                    assert_eq!(asking, off.ask());
                    standing = Some(asking);
                }
                3 => standing = None,
                _ => {
                    let a = 17 + next(300);
                    let b = (a + next(200)).min(316);
                    let new = on.ask();
                    assert_eq!(new, off.ask());
                    let now = standing.unwrap_or(new);
                    let (head, tail) = (next(2) == 0, next(2) == 0);
                    let whole = move |p| !(p == a && head || p == b && tail);
                    let (runs_on, skipped) = on.refresh_at(now, a, b, true, whole);
                    let (runs_off, none) = off.refresh_at(now, a, b, false, whole);
                    assert_eq!(runs_on, runs_off);
                    assert_eq!(on.copied, off.copied);
                    assert_eq!(none, 0);
                    passed += skipped;
                }
            }
        }
        assert!(passed > 0);
    }

    #[test]
    fn every_note_moves_its_chunks_mark_and_none_while_off() {
        let mut w = Written::new();
        w.note(3, 9, false);
        let mut marks = Vec::new();
        let mut noted = Vec::new();
        w.extend_noted(0, 64, Some(&mut marks), &mut noted);
        assert_eq!(noted, [(3, 9)]);
        assert!(marks.is_empty());
        w.note(3, 9, true);
        w.note(33, 9, true);
        noted.clear();
        w.extend_noted(0, 64, Some(&mut marks), &mut noted);
        assert_eq!(marks, [(0, 1), (1, 2)]);
        w.note(3, 9, true);
        marks.clear();
        noted.clear();
        w.extend_noted(0, 32, Some(&mut marks), &mut noted);
        assert_eq!(marks, [(0, 3)]);
        assert_eq!(w.get(&33), Some(&9), "read as the map it holds");
    }
}
