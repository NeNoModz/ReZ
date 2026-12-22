//! Selecting flights for cross-queue dependency checks. The title fence
//! remains separate because a wait inside a flight can precede its copyback.

pub(crate) fn covered(title: u64, completed: u64, waited: u64) -> u64 {
    title.max(completed).max(waited)
}

/// Only actual flight fences count. Helper signals and marks can also
/// advance the queue's signalled value without adding a flight.
pub(crate) fn newest(fences: impl DoubleEndedIterator<Item = u64>, covered: u64) -> Option<u64> {
    fences.rev().find(|&value| value > covered)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covered_prefix_never_needs_a_completion_read() {
        for latest in 0..=16 {
            for title in 0..=16 {
                for waited in 0..=16 {
                    for done in (0..=16).chain([u64::MAX]) {
                        let skip = latest <= covered(title, 0, waited);
                        let empty = latest <= covered(title, done, waited);
                        assert!(!skip || empty);
                    }
                }
            }
        }
    }

    #[test]
    fn send_matches_forward_scan_with_missing_flights_and_intermediate_signals() {
        for mask in 0u32..64 {
            let fences = || (1u64..=6).filter(|&v| mask & (1u32 << (v - 1)) != 0);
            for done in 0..=7 {
                for waited in 0..=7 {
                    let old = fences().filter(|&v| v > done).rfind(|&v| v > waited);
                    assert_eq!(newest(fences(), covered(0, done, waited)), old);
                }
            }
        }
    }

    #[test]
    fn pruning_preserves_effective_shared_and_copyback_waits() {
        // Arbitrary subsets represent dependencies determined with the
        // original title floor. A wait already issued never needs reissuing.
        for mask in 0u32..64 {
            for title in 0u64..=7 {
                for done in 0..=7 {
                    for waited in 0..=7 {
                        let select = |floor| {
                            let shared = (1u64..=6)
                                .filter(|&v| v > floor && mask & (1u32 << (v - 1)) != 0)
                                .max()
                                .unwrap_or(0);
                            shared.max(waited)
                        };
                        assert_eq!(select(title.max(done)), select(covered(title, done, waited)));
                    }
                }
            }
        }
    }
}
