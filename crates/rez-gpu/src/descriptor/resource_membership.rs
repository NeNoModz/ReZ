//! Membership of a frame set's held resource identities. The existing
//! vector remains the sole owner of the resource handles, in insertion order.

use std::collections::HashSet;

/// Small sets have a cheap contiguous scan and need no extra allocation.
/// Promote only after this many distinct resources have accumulated.
const PROMOTE_AT: usize = 64;

#[derive(Default)]
pub(super) struct Membership {
    keys: Option<HashSet<usize>>,
}

impl Membership {
    /// Whether the identity is new. The caller holds the owning vector's
    /// lock and must append the resource on true; neither list ever removes
    /// an individual resource. Identity is exactly the original raw pointer
    /// equality, not a query for another COM interface or an owning reference.
    pub(super) fn is_new<T>(&mut self, held: &[T], key: usize, identity: impl Fn(&T) -> usize) -> bool {
        if let Some(keys) = &mut self.keys {
            return keys.insert(key);
        }
        if held.len() < PROMOTE_AT {
            return !held.iter().any(|r| identity(r) == key);
        }
        let mut keys: HashSet<_> = held.iter().map(identity).collect();
        let new = keys.insert(key);
        self.keys = Some(keys);
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[test]
    fn promotes_on_threshold_and_matches_linear_membership() {
        let mut membership = Membership::default();
        let mut held = Vec::new();
        for key in 0..PROMOTE_AT {
            assert!(membership.is_new(&held, key, |r| *r));
            held.push(key);
            if held.len() < PROMOTE_AT {
                assert!(!membership.is_new(&held, key, |r| *r));
            }
            assert!(membership.keys.is_none());
        }
        assert!(!membership.is_new(&held, 0, |r| *r));
        assert!(membership.keys.is_some());
        let mut baseline = held.clone();
        for n in 0..4096 {
            let key = (n * 197) % 521;
            let expected = !baseline.contains(&key);
            if expected {
                baseline.push(key);
            }
            let new = membership.is_new(&held, key, |r| *r);
            assert_eq!(new, expected);
            if new {
                held.push(key);
            }
        }
        assert_eq!(held, baseline);
        assert_eq!(membership.keys.as_ref().unwrap().len(), held.len());
    }

    #[test]
    fn reset_does_not_retain_objects_or_change_drop_order() {
        struct Hold {
            key: usize,
            serial: usize,
            dropped: Rc<RefCell<Vec<usize>>>,
        }
        impl Drop for Hold {
            fn drop(&mut self) {
                self.dropped.borrow_mut().push(self.serial);
            }
        }
        fn run(use_index: bool) -> Vec<usize> {
            let dropped = Rc::new(RefCell::new(Vec::new()));
            let mut membership = Membership::default();
            let mut held: Vec<Hold> = Vec::new();
            for serial in 0..(3 * PROMOTE_AT) {
                let hold = Hold { key: serial % (PROMOTE_AT + 1), serial, dropped: dropped.clone() };
                let new = if use_index {
                    membership.is_new(&held, hold.key, |r| r.key)
                } else {
                    !held.iter().any(|r| r.key == hold.key)
                };
                if new {
                    held.push(hold);
                }
            }
            let before_reset = dropped.borrow().clone();
            assert_eq!(held.len(), PROMOTE_AT + 1);
            assert_eq!(before_reset, (PROMOTE_AT + 1..3 * PROMOTE_AT).collect::<Vec<_>>());
            // Ending the FrameSet drops the CPU index, not the resources.
            membership = Membership::default();
            assert_eq!(*dropped.borrow(), before_reset);
            assert!(membership.keys.is_none());
            // Retirement still consumes the first-seen vector in order.
            for hold in held {
                drop(hold);
            }
            assert_eq!(&dropped.borrow()[before_reset.len()..], &(0..=PROMOTE_AT).collect::<Vec<_>>());
            // A new frame set can hold the same raw pointer again.
            assert!(membership.is_new::<Hold>(&[], 0, |r| r.key));
            let result = dropped.borrow().clone();
            result
        }
        assert_eq!(run(true), run(false));
    }
}
