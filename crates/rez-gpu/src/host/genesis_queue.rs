//! Genesis cross-queue scheduler.
//!
//! Every submission owns an interval of a monotonically increasing queue
//! fence. A wait for its end also covers the entire prefix. Work backwards
//! from the other queue's tail and stop at the first conflict. That single
//! fence joins all required predecessors, including implicit texture reads.
//! The copy queue, setup ordering, intermediate marks and lifetimes stay
//! under the same host locks as the actual D3D12 command submission.
use super::{CardPlan, FlightTouch, Host, HostList, Late, PreludeNotes, Touch, line, ranges_meet};
use crate::queues;
use std::sync::atomic::Ordering;

#[derive(Clone, Copy, Debug, Default)]
struct Dependency {
    value: u64,
    reason: usize,
}

impl Dependency {
    #[inline]
    fn include(&mut self, value: u64, reason: usize) {
        if value > self.value {
            *self = Self { value, reason };
        }
    }
}

/// Return on the first ordering requirement. Shared read-only held buffers
/// are counted in diagnostics but do not constitute an edge (see meet).
#[inline]
fn conflicts(a: &Touch, b: &Touch, title_floor: u64, newest: bool) -> Option<usize> {
    if (a.rt_write && (b.rt_read || b.rt_write))
        || (b.rt_write && a.rt_read)
        || (!a.card.is_empty() && !b.card.is_empty())
    {
        return Some(queues::WHY_SHARED);
    }
    // A non-writing copy-back layout transition by the submitting queue
    // needs the opposite tail even when neither list names the texture.
    // When both name it, meet() already requires the same fence.
    // An intermediate title mark may precede the flight's copy-back.
    // This floor must exclude host-side waits.
    if (newest && a.bracket_read_only) || b.bracket_read_only || (b.bracket_any && title_floor > b.from) {
        return Some(queues::WHY_UNTOLD);
    }
    let (small, large) = if a.textures.len() < b.textures.len() { (a, b) } else { (b, a) };
    for (key, u) in &small.textures {
        if let Some(v) = large.textures.get(key)
            && (u.write || v.write || u.bracket || v.bracket)
        {
            return Some(queues::WHY_SHARED);
        }
    }
    for (writer, user) in [(a, b), (b, a)] {
        for (id, w) in &writer.writes {
            if user.reads.get(id).is_some_and(|r| ranges_meet(r, w))
                || user.writes.get(id).is_some_and(|r| ranges_meet(r, w))
                || user.steps.get(id).is_some_and(|r| ranges_meet(r, w))
                || user.card.contains(id)
                || user.fills.contains(id)
            {
                return Some(queues::WHY_SHARED);
            }
        }
        if writer.fills.iter().any(|id| user.card.contains(id)) {
            return Some(queues::WHY_SHARED);
        }
    }
    None
}

/// The iterator is lazy: skipped flights never materialize their resource
/// maps. Unknown footprints are a conservative dependency.
fn resolve<'a>(
    mut need: Dependency,
    touch: &Touch,
    title_floor: u64,
    newest_first: impl Iterator<Item = (u64, Option<&'a Touch>)>,
) -> Dependency {
    for (index, (fence, other)) in newest_first.enumerate() {
        let reason = match other {
            Some(other) => conflicts(touch, other, title_floor, index == 0),
            None => Some(queues::WHY_SHARED),
        };
        if let Some(why) = reason {
            need.include(fence, why);
            break;
        }
    }
    need
}

impl Host {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn genesis_schedule(
        &self,
        runs: &[&HostList],
        card: Option<&CardPlan>,
        noted: PreludeNotes,
        from: u64,
        own: bool,
        queue: usize,
        title: u64,
        floor: u64,
        setup: bool,
    ) -> FlightTouch {
        let other = queues::other(queue);
        let tail = self.signalled[other].load(Ordering::Acquire);
        let mut need = Dependency::default();
        // Graphics already did title/setup ordering before the helper sends.
        if queue == queues::COMPUTE {
            need.include(title, queues::WHY_TITLE);
            if setup {
                need.include(tail, queues::WHY_SETUP);
            }
            need.include(self.sends_at.load(Ordering::Acquire), queues::WHY_SEND);
        }
        let mut covered = floor.max(need.value);
        if tail > covered {
            covered = covered.max(self.waited.lock().unwrap_or_else(|e| e.into_inner())[queue]);
        }
        if tail > covered {
            // SAFETY: read-only query on this host's live opposite fence.
            covered = covered.max(unsafe { self.fences[other].GetCompletedValue() });
        }
        // Private present lists are not detached with the flight. Capture
        // their footprint now. Title lists can be materialized later.
        let tracked = if own || tail > covered {
            let touch = Box::new(Touch::of(runs, card, &noted, from));
            if tail > covered {
                let outstanding = line();
                let candidates = outstanding
                    .line
                    .iter()
                    .rev()
                    .filter_map(|item| match item {
                        Late::Run(f) if f.queue == other => Some(f),
                        _ => None,
                    })
                    .take_while(|f| f.fence > covered)
                    .map(|f| (f.fence, f.touch_ref()));
                need = resolve(need, &touch, floor, candidates);
            }
            FlightTouch::Ready(touch)
        } else {
            FlightTouch::Pending {
                noted,
                from,
                built: std::sync::OnceLock::new(),
            }
        };
        // Do not hold the flight lock while asking the driver for a wait.
        if need.value != 0 {
            self.order(queue, need.value, need.reason);
        }
        tracked
    }
}

#[cfg(test)]
mod tests {
    use super::super::{TexUse, TouchRanges, across};
    use super::*;

    fn footprint(mut seed: u32, from: u64) -> Touch {
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed >> 16
        };
        let mut t = Touch {
            from,
            ..Touch::default()
        };
        for _ in 0..(next() % 8) {
            let key = (next() % 4) as usize;
            let lo = (next() % 7) as usize;
            let range = TouchRanges::One((lo, lo + 1 + (next() % 3) as usize));
            match next() % 11 {
                0..=2 => {
                    t.textures.insert(
                        key,
                        TexUse {
                            write: next() % 2 == 0,
                            bracket: next() % 2 == 0,
                        },
                    );
                }
                3 => {
                    t.writes.insert(key, range);
                }
                4 => {
                    t.reads.insert(key, range);
                }
                5 => {
                    t.steps.insert(key, range);
                }
                6 => {
                    t.fills.insert(key);
                }
                7 => {
                    t.card.insert(key);
                }
                8 => {
                    t.held.insert(key);
                }
                9 => t.rt_write = true,
                _ => t.rt_read = true,
            }
        }
        t.bracket_any = t.textures.values().any(|u| u.bracket);
        t.bracket_read_only = t.textures.values().any(|u| u.bracket && !u.write);
        t
    }

    #[test]
    fn genesis_matches_existing_fence_for_mixed_queues_and_intermediate_marks() {
        for seed in 1..=1500 {
            let t = footprint(seed, 0);
            let pending: Vec<_> = (0..8)
                .map(|i| footprint(seed * 19 + i, u64::from(i * 3)))
                .collect();
            for floor in [0u64, 1, 4, 9, 16, 23, 24] {
                let waited = u64::from(seed % 13);
                let completed = u64::from(seed % 8);
                let covered = floor.max(waited).max(completed);
                let flights: Vec<_> = pending
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.from + 3 > covered)
                    .map(|(i, f)| (f.from + 3, ((seed as usize + i) % 29 != 0).then_some(f)))
                    .collect();
                let (shared, implicit) = across(queues::COMPUTE, &t, &flights, waited, floor);
                for mandatory in [0, 5, 14, 24] {
                    let need = Dependency {
                        value: mandatory,
                        reason: queues::WHY_SEND,
                    };
                    let result = resolve(
                        need,
                        &t,
                        floor,
                        flights
                            .iter()
                            .rev()
                            .copied()
                            .take_while(|x| x.0 > mandatory),
                    );
                    assert_eq!(
                        result.value,
                        mandatory.max(shared).max(implicit.map_or(0, |x| x.0)),
                        "seed={seed} floor={floor} mandatory={mandatory}"
                    );
                }
            }
        }
    }

    #[test]
    fn genesis_stops_before_building_covered_resource_maps() {
        let new = Touch {
            rt_read: true,
            ..Touch::default()
        };
        let write = Touch {
            rt_write: true,
            ..Touch::default()
        };
        let mut inspected = 0;
        let iter = (1..=128).rev().map(|value| {
            inspected += 1;
            (value, Some(&write))
        });
        let fence = resolve(Dependency::default(), &new, 0, iter);
        assert_eq!((fence.value, inspected), (128, 1));
    }
}
