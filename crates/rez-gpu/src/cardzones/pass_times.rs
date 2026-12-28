//! Title-list GPU intervals. Only the completion path may supply ticks.
//! One bucket per pass and logical host queue. Concurrent queues are never
//! added together. A window is an average over rendered frames, not a trace
//! of the most recently presented frame.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const MAX_LABELS: usize = 4096;

pub fn enabled() -> bool {
    static ACTIVE: OnceLock<bool> = OnceLock::new();
    *ACTIVE.get_or_init(|| std::env::var("REZ_PASS_TIMES").is_ok_and(|v| v == "1"))
}

// Exact title compute shader IDs from the replacement packs and indirect.rs. These identify work
// even when a vendor uses translated DXIL instead of the replacement.
pub(super) fn compute(hash: &str) -> Option<&'static str> {
    Some(match hash {
        "2dc364df5d3278b8" => "GI gather opaque",
        "940c2635dc1312f4" => "GI gather translucent",
        "34fb51b8a0312e82" => "GI temporal",
        "39f0e9aeb156a61c" => "GI probe activation",
        "0f9382de73901605" | "306e8053bb5c7b83" | "3adb6fc86da11a5b" | "f22a76fcb967ee59"
        | "f76abe011ea678b3" => "GI probe trace",
        "41d9434155880e8a" | "6d7fe7745ab9c6d8" | "08e50a381bf0a55d" | "0fa0a1fcb90a8d21"
        | "381ef16494cc782d" | "8e5d070d8d4793ea" => "RT V-buffer trace",
        "47c46db387f30d7e" | "645f920002a6a43f" => "Deferred gather",
        "0908c3a85098c08c" => "Cloud density",
        "6697dff15287e544" | "e71c92f2a86c8760" => "Froxel march",
        "1aa247ed3653b616" => "Water tile lists",
        "6871d6e4b3ac9a10" | "926c46bab3b86bd6" | "a10179ab7eda0dc3" => "Water transmission",
        "07c93bfb77fecebb" => "Full-rate shadow rays",
        "002e93a6cc2aa355" => "Half-rate shadow rays",
        "0e64f14fae060d04" => "Quarter-rate shadow rays",
        "96ccb14ef981fd85" => "Eighth-rate shadow rays",
        "559d9f0184e15fe3" => "Checkerboard shadow rays",
        "1250dc0656b3c091" | "7ec122fc9eedf367" | "ffd9788ba9fec033" | "221925bf9ed4e06e"
        | "22f3f0f74693bff9" | "693d1d787d4a22eb" | "813783478ebb80e6" => "Temporal RT shadows",
        "0ea6fac38d096770" => "Shadow denoise",
        "34992f2b65a789a5" | "71883e40620a567a" => "Reflection temporal resolve",
        "63381c3250b287fa" | "ff6fdf23ce0b9048" => "Reflection spatial filter",
        "1f1fbd86759b3da2" | "b96880482a17f632" => "Decal classification",
        "e4a9f58e3acfcf7b" | "c4183d3cbee28e8e" => "Decal resolve",
        "cad2edef5ecea3ba" => "Transmission",
        "191ecaed66eea3b1" => "Cascade shadow resolve",
        _ => return None,
    })
}

#[derive(Default)]
struct Window {
    ticks: [HashMap<String, u64>; 2],
    partial: bool,
    dropped_labels: u64,
    present: Present,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Present {
    pub calls: u64,
    pub total_us: u64,
    pub longest_us: u64,
}

impl Present {
    pub fn average_ms(self) -> f64 {
        self.total_us as f64 / self.calls.max(1) as f64 / 1000.0
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Snapshot {
    pub rows: Vec<(usize, String, f64)>,
    pub partial: bool,
    pub dropped_labels: u64,
    pub dropped_queries: u64,
    pub unavailable_lists: u64,
    pub present: Present,
}

impl Window {
    fn add<'a>(
        &mut self,
        queue: usize,
        names: impl Iterator<Item = &'a str>,
        ticks: &[u64],
        clipped: bool,
    ) {
        self.partial |= clipped;
        for (name, pair) in names.zip(ticks.windows(2)) {
            let Some(span) = pair[1].checked_sub(pair[0]) else {
                self.partial = true;
                continue;
            };
            if span == 0 {
                continue;
            }
            let map = &mut self.ticks[queue];
            if let Some(sum) = map.get_mut(name) {
                *sum = sum.saturating_add(span);
            } else if map.len() < MAX_LABELS {
                map.insert(name.to_owned(), span);
            } else {
                self.partial = true;
                self.dropped_labels = self.dropped_labels.saturating_add(1);
            }
        }
    }

    fn finish(self, hz: [Option<u64>; 2], frames: u32) -> Snapshot {
        let mut out = Snapshot {
            partial: self.partial,
            dropped_labels: self.dropped_labels,
            present: self.present,
            ..Default::default()
        };
        for (queue, map) in self.ticks.into_iter().enumerate() {
            let Some(freq) = hz[queue].filter(|&v| v > 0 && frames > 0) else {
                out.partial |= !map.is_empty();
                continue;
            };
            let scale = 1000.0 / freq as f64 / f64::from(frames);
            out.rows.extend(
                map.into_iter()
                    .map(|(name, ticks)| (queue, name, ticks as f64 * scale)),
            );
        }
        out.rows
            .sort_unstable_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)).then(a.1.cmp(&b.1)));
        out
    }
}

static CURRENT: Mutex<Option<Window>> = Mutex::new(None);
static LAST: Mutex<Option<Snapshot>> = Mutex::new(None);

pub(super) enum Dropped {
    Query,
    Bank,
}

static DROPPED_QUERIES: AtomicU64 = AtomicU64::new(0);
static UNAVAILABLE_LISTS: AtomicU64 = AtomicU64::new(0);

pub(super) fn note_drop(reason: Dropped) {
    let counter = match reason {
        Dropped::Query => &DROPPED_QUERIES,
        Dropped::Bank => &UNAVAILABLE_LISTS,
    };
    counter.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn present(elapsed: Duration) {
    if !enabled() {
        return;
    }
    let us = elapsed.as_micros() as u64;
    let mut locked = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    let present = &mut locked.get_or_insert_with(Window::default).present;
    present.calls += 1;
    present.total_us = present.total_us.saturating_add(us);
    present.longest_us = present.longest_us.max(us);
}

pub(super) fn record<'a>(
    queue: usize,
    names: impl Iterator<Item = &'a str>,
    ticks: &[u64],
    clipped: bool,
) {
    let mut locked = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    // A clipped final interval includes unknown subsequent work. Omit it.
    let end = ticks.len().saturating_sub(usize::from(clipped));
    locked
        .get_or_insert_with(Window::default)
        .add(queue, names, &ticks[..end], clipped);
}

pub(super) fn finish(hz: [Option<u64>; 2], frames: u32) -> Snapshot {
    let window = CURRENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .unwrap_or_default();
    let mut result = window.finish(hz, frames);
    result.dropped_queries = DROPPED_QUERIES.swap(0, Ordering::Relaxed);
    result.unavailable_lists = UNAVAILABLE_LISTS.swap(0, Ordering::Relaxed);
    result.partial |= result.dropped_queries != 0 || result.unavailable_lists != 0;
    let mut rows: Vec<_> = result.rows.iter().take(5).cloned().collect();
    if !rows.iter().any(|(_, title, _)| title == "the present's copy") {
        if let Some(present) = result.rows.iter().find(|(_, title, _)| title == "the present's copy") {
            rows.push(present.clone());
        }
    }
    let top = Snapshot {
        rows,
        partial: result.partial,
        dropped_labels: result.dropped_labels,
        dropped_queries: result.dropped_queries,
        unavailable_lists: result.unavailable_lists,
        present: result.present,
    };
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(top);
    result
}

pub(crate) fn read() -> Option<Snapshot> {
    enabled().then(|| {
        LAST.lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_rates_and_rendered_denominator() {
        let mut w = Window::default();
        w.add(0, ["a", "b", "a"].into_iter(), &[100, 150, 170, 220], false);
        w.add(1, ["a"].into_iter(), &[50, 250], false);
        let s = w.finish([Some(1000), Some(4000)], 10);
        assert_eq!(
            s.rows,
            [
                (0, "a".into(), 10.),
                (1, "a".into(), 5.),
                (0, "b".into(), 2.)
            ]
        );
        assert!(!s.partial);
    }

    #[test]
    fn reject_bad_clock_and_inverted_intervals() {
        for hz in [None, Some(0), Some(1000)] {
            let mut w = Window::default();
            w.add(0, ["bad"].into_iter(), &[200, 1], false);
            w.add(1, ["bad"].into_iter(), &[1, 200], false);
            let s = w.finish([Some(1), hz], if hz == Some(1000) { 0 } else { 1 });
            assert!(s.partial && s.rows.is_empty());
        }
    }

    #[test]
    fn discard_overflow_tail_and_expire_previous_window() {
        record(0, ["good", "mixed"].into_iter(), &[1, 11, 900], true);
        let s = finish([Some(1000); 2], 1);
        assert!(s.partial);
        assert_eq!(s.rows, [(0, "good".into(), 10.)]);
        assert!(finish([Some(1000); 2], 1).rows.is_empty());
    }

    #[test]
    fn overflow_has_a_hard_bound() {
        let mut w = Window::default();
        for k in 0..=MAX_LABELS {
            let name = k.to_string();
            w.add(0, std::iter::once(name.as_str()), &[0, 1], false);
        }
        let s = w.finish([Some(1000); 2], 1);
        assert!(s.partial);
        assert_eq!(s.rows.len(), MAX_LABELS);
        assert_eq!(s.dropped_labels, 1);
    }

    #[test]
    fn exact_compute_ids_only() {
        assert_eq!(compute("2dc364df5d3278b8"), Some("GI gather opaque"));
        assert_eq!(compute("559d9f0184e15fe3"), Some("Checkerboard shadow rays"));
        assert_eq!(compute("002e93a6cc2aa355"), Some("Half-rate shadow rays"));
        assert_eq!(compute("71883e40620a567a"), Some("Reflection temporal resolve"));
        assert_eq!(compute("2dc364df5d3278b8-extra"), None);
        assert_eq!(compute(""), None);
    }
}
