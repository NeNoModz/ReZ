//! The submission lock serializes copy sends and signals. A clean check
//! needs only a read. Keep the original claim when work is pending.
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) fn take_pending(pending: &AtomicBool, fast: bool) -> bool {
    (!fast || pending.load(Ordering::Relaxed)) && pending.swap(false, Ordering::Relaxed)
}

/// Per host queue, observations of (copy fence reached, host GPU clock).
/// The CPU reads the fence *before* calibrating the clock, so this bounds
/// completion from above. No timestamps run on the copy queue itself.
pub(crate) struct Observations(Vec<(u64, u64)>);

impl Observations {
    pub(crate) fn new(samples: impl Iterator<Item = (u64, u64)>) -> Self {
        let mut points: Vec<_> = samples
            .filter(|&(done, tick)| done != 0 && done != u64::MAX && tick != 0)
            .collect();
        // A landed submission may contribute many lists, in arbitrary order.
        points.sort_unstable_by_key(|&(_, tick)| tick);
        let mut highest = 0;
        points.retain(|&(done, _)| {
            if done <= highest {
                return false;
            }
            highest = done;
            true
        });
        Self(points)
    }

    /// Ticks in [begin, end) known to be after the requested copy fence.
    /// A missing observation (including a report boundary) proves nothing.
    pub(crate) fn after(&self, target: u64, begin: u64, end: u64) -> u64 {
        if target == 0 {
            return 0;
        }
        let i = self.0.partition_point(|&(done, _)| done < target);
        self.0
            .get(i)
            .map_or(0, |&(_, tick)| end.saturating_sub(begin.max(tick)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_matches_swap_for_all_short_upload_sequences() {
        for mask in 0..4096 {
            let pending = AtomicBool::new(false);
            let baseline = AtomicBool::new(false);
            for i in 0..12 {
                if mask & (1 << i) != 0 {
                    pending.store(true, Ordering::Relaxed);
                    baseline.store(true, Ordering::Relaxed);
                } else {
                    assert_eq!(take_pending(&pending, true), take_pending(&baseline, false));
                }
            }
            assert_eq!(take_pending(&pending, true), take_pending(&baseline, false));
        }
    }

    #[test]
    fn only_count_the_observed_tail_of_a_gap() {
        let obs = Observations::new([(8, 160), (4, 90), (8, 150), (11, 220)].into_iter());
        assert_eq!(obs.after(4, 100, 200), 100);
        assert_eq!(obs.after(5, 100, 200), 50);
        assert_eq!(obs.after(8, 100, 200), 50);
        assert_eq!(obs.after(9, 100, 200), 0);
        assert_eq!(obs.after(12, 100, 200), 0);
    }

    #[test]
    fn device_removal_missing_clock_and_unknown_target_are_inconclusive() {
        let obs = Observations::new([(u64::MAX, 1), (8, 0), (0, 20), (2, 75)].into_iter());
        assert_eq!(obs.after(8, 1, 90), 0);
        assert_eq!(obs.after(0, 1, 90), 0);
        assert_eq!(obs.after(2, 1, 75), 0);
    }

    #[test]
    fn compare_with_linear_search_over_shuffled_samples() {
        let samples: Vec<_> = (1..=1000)
            .map(|i| ((i * 73) % 157, (i * 311) % 997))
            .collect();
        let obs = Observations::new(samples.iter().copied());
        for target in 1..=160 {
            for begin in (0..1000).step_by(17) {
                let end = begin + 23u64;
                let expected = samples
                    .iter()
                    .filter(|&&(done, tick)| done >= target && tick > 0)
                    .map(|&(_, tick)| end.saturating_sub(begin.max(tick)))
                    .max()
                    .unwrap_or(0);
                assert_eq!(obs.after(target, begin, end), expected);
            }
        }
    }
}
