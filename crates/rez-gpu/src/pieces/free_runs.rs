//! First-fit allocator for one geometry buffer. This module can also be
//! compiled standalone with rustc --edition=2024 -O --test free_runs.rs.
use std::collections::BTreeMap;

pub(crate) struct FreeRuns {
    runs: BTreeMap<u32, u32>,
    // Never smaller than the longest run. A full unsuccessful search learns
    // its exact length. Allocation can only shorten runs, and a release can
    // only lengthen the run it creates, including both neighbours.
    upper: u32,
}

impl FreeRuns {
    pub(crate) fn new(units: u32) -> Self {
        Self { runs: BTreeMap::from([(0, units)]), upper: units }
    }

    pub(crate) fn take(&mut self, n: u32) -> Option<u32> {
        if n > self.upper {
            return None;
        }
        let mut longest = 0;
        let found = self.runs.iter().find(|&(_, &len)| {
            longest = longest.max(len);
            len >= n
        });
        let Some((&first, &len)) = found else {
            self.upper = longest;
            return None;
        };
        self.runs.remove(&first);
        if len > n {
            self.runs.insert(first + n, len - n);
        }
        Some(first)
    }

    pub(crate) fn give(&mut self, mut first: u32, mut n: u32) {
        if let Some((&a, &len)) = self.runs.range(..first).next_back()
            && a + len == first
        {
            self.runs.remove(&a);
            first = a;
            n += len;
        }
        if let Some(&len) = self.runs.get(&(first + n)) {
            self.runs.remove(&(first + n));
            n += len;
        }
        self.runs.insert(first, n);
        self.upper = self.upper.max(n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hint::black_box;
    use std::time::Instant;

    #[test]
    fn merge_after_miss_can_satisfy_exact_fit() {
        let mut free = FreeRuns::new(12);
        assert_eq!(free.take(4), Some(0));
        assert_eq!(free.take(4), Some(4));
        free.give(0, 4);
        assert_eq!(free.take(5), None);
        assert_eq!(free.upper, 4);
        free.give(4, 4);
        assert_eq!(free.take(12), Some(0));
        assert_eq!(free.take(1), None);
        assert_eq!(free.upper, 0);
        free.give(0, 12);
        assert_eq!(free.take(12), Some(0));
    }

    #[test]
    fn randomized_first_fit_matches_independent_bitmap() {
        let mut seed = 7u64;
        let mut rand = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as usize
        };
        let mut free = FreeRuns::new(512);
        let mut used = [false; 512];
        let mut live: Vec<(usize, usize)> = Vec::new();
        for step in 0..50_000 {
            if !live.is_empty() && rand() % 100 < 43 {
                let (start, n) = live.swap_remove(rand() % live.len());
                used[start..start + n].fill(false);
                free.give(start as u32, n as u32);
            } else {
                let n = 1 + rand() % 96;
                let mut consecutive = 0;
                let expected = used.iter().enumerate().find_map(|(i, &busy)| {
                    consecutive = if busy { 0 } else { consecutive + 1 };
                    (consecutive == n).then(|| i + 1 - n)
                });
                assert_eq!(free.take(n as u32), expected.map(|i| i as u32), "step {step}");
                if let Some(start) = expected {
                    used[start..start + n].fill(true);
                    live.push((start, n));
                }
            }
            assert!(free.runs.values().all(|&n| n <= free.upper));
        }
    }

    // The pre-change take_units search, including allocation on a hit.
    fn baseline(free: &mut BTreeMap<u32, u32>, n: u32) -> Option<u32> {
        let (&first, &len) = free.iter().find(|&(_, &len)| len >= n)?;
        free.remove(&first);
        if len > n {
            free.insert(first + n, len - n);
        }
        Some(first)
    }

    // Run the optimized test executable with --ignored --nocapture.
    #[test]
    #[ignore = "manual CPU timing"]
    fn fragmented_misses() {
        const REQUESTS: usize = 4096;
        for holes in [8u32, 128, 1024] {
            let mut times = [[0u128; 9]; 2];
            for round in 0..10 {
                for j in 0..2 {
                    let variant = (round + j) % 2;
                    let mut free = FreeRuns::new(holes * 128);
                    assert_eq!(free.take(holes * 128), Some(0));
                    for i in 0..holes {
                        free.give(i * 128, 64);
                    }
                    let start = Instant::now();
                    for i in 0..REQUESTS {
                        let n = black_box(65 + (i % 448) as u32);
                        let result = if variant == 0 {
                            baseline(black_box(&mut free.runs), n)
                        } else {
                            black_box(&mut free).take(n)
                        };
                        assert_eq!(result, None);
                    }
                    let ns = start.elapsed().as_nanos();
                    if round > 0 {
                        times[variant][round - 1] = ns;
                    }
                }
            }
            for row in &mut times {
                row.sort_unstable();
            }
            println!(
                "holes={holes} misses={REQUESTS} baseline_visits={} bounded_visits={holes} median_baseline_ns={} median_bounded_ns={}",
                holes as usize * REQUESTS, times[0][4], times[1][4]
            );
        }
    }
}
