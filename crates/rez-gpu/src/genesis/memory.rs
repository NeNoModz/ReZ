//! Genesis adjusts new buffer heap sizes and the lifetime of unused copies.
//! It never changes texture bands, streaming budgets or the allocation of a
//! resource the game has requested. The existing DXGI sample drives the
//! policy, including during loads that do not advance the frame counter.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// Written under cardmem's existing sample lock. A stale read can only
/// affect the size of the next heap or the next once-per-second sweep.
static CONSERVING: AtomicBool = AtomicBool::new(false);
static CONSERVING_SAMPLES: AtomicU64 = AtomicU64::new(0);
static SMALLER_HEAPS: AtomicU64 = AtomicU64::new(0);
static IDLE_SPARE_BYTES: AtomicU64 = AtomicU64::new(0);
static EARLY_WINDOW_BYTES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn conserving() -> bool {
    CONSERVING.load(Relaxed)
}

pub(crate) fn smaller_heap() {
    SMALLER_HEAPS.fetch_add(1, Relaxed);
}

pub(crate) fn retired_spare(bytes: u64) {
    IDLE_SPARE_BYTES.fetch_add(bytes, Relaxed);
}

/// Counts since the previous card memory summary. Heap counts describe
/// allocations, not net savings. A burst may need several smaller heaps.
pub(crate) fn counts() -> [u64; 4] {
    [
        &CONSERVING_SAMPLES,
        &SMALLER_HEAPS,
        &IDLE_SPARE_BYTES,
        &EARLY_WINDOW_BYTES,
    ]
    .map(|c| c.swap(0, Relaxed))
}

pub(crate) struct Headroom {
    previous: Option<u64>,
    burst: u64,
    conserving: bool,
}

impl Headroom {
    pub(crate) const NEW: Self = Self {
        previous: None,
        burst: 0,
        conserving: false,
    };

    pub(crate) fn publish(&mut self, figures: Option<(u64, u64, u64)>) {
        self.step(figures);
        CONSERVING.store(self.conserving, Relaxed);
        if self.conserving {
            CONSERVING_SAMPLES.fetch_add(1, Relaxed);
        }
    }

    fn step(&mut self, figures: Option<(u64, u64, u64)>) {
        let Some((budget, used, target)) = figures.filter(|&(budget, _, _)| budget != 0) else {
            *self = Self::NEW;
            return;
        };
        // A shrinking system budget and new allocations both consume room.
        // Reserve one repeat of a recent loss, bounded between about 3% and
        // 8% of the budget. Decay by an eighth per sample after a burst.
        let room = target.saturating_sub(used);
        let loss = self
            .previous
            .replace(room)
            .unwrap_or(room)
            .saturating_sub(room);
        self.burst = loss
            .max(self.burst - self.burst.div_ceil(8))
            .min(budget / 12);
        let reserve = self.burst.max(budget / 32);
        // A little extra room to leave avoids oscillating at heap boundaries.
        let hysteresis = if self.conserving { budget / 64 } else { 0 };
        self.conserving = room <= reserve + hysteresis;
    }
}

/// Use the established small-card size only for automatic DEFAULT buffer
/// heaps. Two maximum-size pieces still fit. Existing heaps keep their size.
pub(crate) fn heap_bytes(normal: u64, small: u64, conserving: bool) -> u64 {
    if conserving {
        normal.min(small)
    } else {
        normal
    }
}

/// Keep the shorter RAM timeout if the system is also under pressure.
/// Reference, ownership, frame age and fence checks remain mandatory.
pub(crate) fn window_idle_ms(normal: u64, mapped: bool, conserving: bool) -> u64 {
    if mapped && conserving {
        normal.min(5_000)
    } else {
        normal
    }
}

/// Bound the extra retirements on a single sweep. Windows already due at
/// the ordinary RAM timeout do not consume this allowance.
#[derive(Default)]
pub(crate) struct EarlyWindows(u64);

impl EarlyWindows {
    pub(crate) fn take(&mut self, bytes: u64) -> bool {
        if bytes > (64 << 20) - self.0 {
            return false;
        }
        self.0 += bytes;
        true
    }

    pub(crate) fn report(self) {
        if self.0 != 0 {
            EARLY_WINDOW_BYTES.fetch_add(self.0, Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1 << 20;
    const BUDGET: u64 = 11_000 * MIB;
    const TARGET: u64 = BUDGET / 100 * 88;

    fn sample(state: &mut Headroom, percent: u64) -> bool {
        state.step(Some((BUDGET, BUDGET / 100 * percent, TARGET)));
        state.conserving
    }

    #[test]
    fn rx6750xt_pressure_samples_use_smaller_buffer_heaps() {
        // Synthetic process budget with reported percentages. The samples
        // are independent and do not establish the cause of a device hang.
        for percent in [85, 88, 91] {
            let mut state = Headroom::NEW;
            assert!(sample(&mut state, percent));
            let size = heap_bytes(128 * MIB, 64 * MIB, state.conserving);
            assert_eq!(size, 64 * MIB);
            // With one or two maximum-size 32 MiB pieces the new heap
            // commits 64 MiB less. A full 128 MiB burst still fits in two.
            for pieces in 1..=4u64 {
                let demand = pieces * 32 * MIB;
                assert_eq!(
                    demand.div_ceil(size) * size,
                    if pieces <= 2 { 64 * MIB } else { 128 * MIB }
                );
            }
        }
    }

    #[test]
    fn burst_anticipates_a_repeat_then_recovers_with_hysteresis() {
        let mut state = Headroom::NEW;
        assert!(!sample(&mut state, 74));
        assert!(sample(&mut state, 82));
        for _ in 0..32 {
            sample(&mut state, 82);
        }
        assert!(!state.conserving);
        assert!(!sample(&mut state, 84));
        assert!(sample(&mut state, 85));
        assert!(sample(&mut state, 84));
        assert!(!sample(&mut state, 83));
        assert_eq!(heap_bytes(128 * MIB, 64 * MIB, state.conserving), 128 * MIB);
    }

    #[test]
    fn budget_cut_counts_as_pressure_and_missing_samples_reset_history() {
        let mut state = Headroom::NEW;
        let used = BUDGET / 100 * 82;
        state.step(Some((BUDGET + 1024 * MIB, used, TARGET + 900 * MIB)));
        assert!(!state.conserving);
        state.step(Some((BUDGET, used, TARGET)));
        assert!(state.conserving);
        for unknown in [None, Some((0, 1, 0))] {
            state.step(unknown);
            assert!(!state.conserving);
            assert!(!sample(&mut state, 82));
            assert!(sample(&mut state, 100));
        }
    }

    #[test]
    fn only_idle_card_windows_are_aged_earlier() {
        assert_eq!(window_idle_ms(10_000, true, true), 5_000);
        assert_eq!(window_idle_ms(2_000, true, true), 2_000);
        assert_eq!(window_idle_ms(10_000, false, true), 10_000);
        assert_eq!(window_idle_ms(10_000, true, false), 10_000);
        assert_eq!(heap_bytes(64 * MIB, 64 * MIB, true), 64 * MIB);
    }

    #[test]
    fn extra_window_retirements_are_bounded_even_during_a_burst() {
        let mut sweep = EarlyWindows::default();
        assert!(!sweep.take(u64::MAX));
        assert_eq!((0..256).filter(|_| sweep.take(4 * MIB)).count(), 16);
        assert!(!sweep.take(1));
    }
}
