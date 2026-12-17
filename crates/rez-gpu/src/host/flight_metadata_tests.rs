//! Differential checks of the release flight-metadata optimization. These use
//! the real dependency predicates, not a replacement approximation of them.
use super::*;

pub(super) fn sample_touch(kind: usize, from: u64) -> Touch {
    let mut touch = Touch { from, ..Touch::default() };
    match kind {
        0 => {}
        1 => { touch.textures.insert(1, TexUse { write: false, bracket: false }); }
        2 => { touch.textures.insert(1, TexUse { write: true, bracket: false }); }
        3 => { touch.textures.insert(2, TexUse { write: false, bracket: true }); }
        4 => { touch.textures.insert(2, TexUse { write: true, bracket: true }); }
        5 => { touch.reads.insert(3, TouchRanges::One((4, 8))); }
        6 => { touch.writes.insert(3, TouchRanges::One((6, 10))); }
        7 => { touch.steps.insert(3, TouchRanges::One((5, 9))); }
        8 => { touch.card.insert(3); }
        9 => { touch.fills.insert(3); }
        10 => { touch.held.insert(3); }
        11 => { touch.rt_read = true; }
        12 => { touch.rt_write = true; }
        _ => unreachable!(),
    }
    touch
}

// Keep the reasons of actual waits, as well as the wait targets and their
// order. Ignoring a redundant call to order() must not remove a later wait.
fn effective_waits(
    queue: usize,
    (shared, untold): (u64, Option<(u64, [u32; 2])>),
    base: (u64, usize),
    waited: u64,
    completed: u64,
) -> Vec<(u64, usize)> {
    use crate::queues::{GRAPHICS, WHY_SHARED, WHY_UNTOLD};
    let mut need = base;
    let mut actual = Vec::new();
    let mut waited = waited;
    let mut order = |value, why| {
        if value > waited.max(completed) {
            actual.push((value, why));
            waited = value;
        }
    };
    if queue == GRAPHICS {
        order(shared, WHY_SHARED);
        if let Some((latest, _)) = untold {
            order(latest, WHY_UNTOLD);
        }
    } else {
        if shared > need.0 {
            need = (shared, WHY_SHARED);
        }
        if let Some((latest, _)) = untold
            && latest > need.0
        {
            need = (latest, WHY_UNTOLD);
        }
        order(need.0, need.1);
    }
    actual
}

#[test]
fn flight_metadata_waited_filter_preserves_actual_waits_and_reasons() {
    use crate::queues::{COMPUTE, GRAPHICS, WHY_TITLE};

    // A None Touch is intentionally unknown, e.g. a flight for which no
    // metadata was available. Include this alongside every concrete shape.
    let shapes: Vec<_> = std::iter::once(None)
        .chain((0..13).map(|kind| Some(sample_touch(kind, 2))))
        .collect();
    let to_test: Vec<_> = (0..13).map(|kind| sample_touch(kind, 0)).collect();
    // Two flights, three fence marks before/between them. A title fence
    // within a flight need not wait for a copy back after its last mark.
    const FENCES: [u64; 2] = [3, 7];
    const FLOORS: [u64; 7] = [0, 2, 3, 4, 6, 7, 9];

    for submitting in &to_test {
        for a in &shapes {
            for b in &shapes {
                let all = [(FENCES[0], a.as_ref()), (FENCES[1], b.as_ref())];
                for title_floor in FLOORS {
                    for completed in FLOORS {
                        let original_floor = title_floor.max(completed);
                        let original: Vec<_> = all.iter().copied()
                            .filter(|(fence, _)| *fence > original_floor)
                            .collect();
                        for waited in FLOORS {
                            let effective_floor = original_floor.max(waited);
                            let filtered: Vec<_> = all.iter().copied()
                                .filter(|(fence, _)| *fence > effective_floor)
                                .collect();
                            for queue in [GRAPHICS, COMPUTE] {
                                let before = across(queue, submitting, &original, waited, title_floor);
                                // The filtering floor is NOT the title floor.
                                let after = across(queue, submitting, &filtered, waited, title_floor);
                                for base in [0, 3, 7, 9] {
                                    assert_eq!(
                                        effective_waits(queue, before, (base, WHY_TITLE), waited, completed),
                                        effective_waits(queue, after, (base, WHY_TITLE), waited, completed),
                                        "queue {queue}, title {title_floor}, completed {completed}, waited {waited}, base {base}",
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn flight_metadata_keeps_original_title_floor_for_copyback_brackets() {
    use crate::queues::GRAPHICS;
    let current = Touch::default();
    let flight = sample_touch(4, 4); // title writes the texture, then brackets it
    let flights = [(9, Some(&flight))];
    let waited = 6;
    // The queue is already ordered beyond the flight's first mark, but its
    // title waits are not: the layer must not treat that as entering it.
    assert_eq!(across(GRAPHICS, &current, &flights, waited, 4), (0, None));
    // Entering the flight via title ordering, on the other hand, requests
    // a wait for the copy back at the end, beyond the existing layer wait.
    assert_eq!(across(GRAPHICS, &current, &flights, waited, 5), (0, Some((9, [0, 1]))));
}

#[test]
fn flight_metadata_redundant_held_membership_is_not_a_hazard() {
    for a_kind in 0..13 {
        for b_kind in 0..13 {
            let mut a = sample_touch(a_kind, 0);
            let mut b = sample_touch(b_kind, 0);
            // A held set can intersect any of the other types of names.
            a.held.extend([1, 2, 3]);
            b.held.extend([1, 2, 3]);
            let before = meet(&a, &b).order;
            a.held.clear();
            b.held.clear();
            assert_eq!(meet(&a, &b).order, before, "kinds {a_kind}, {b_kind}");
        }
    }
    let held = sample_touch(10, 0);
    let write = sample_touch(6, 0);
    assert!(!meet(&held, &write).order);
    assert!(!meet(&write, &held).order);
}
