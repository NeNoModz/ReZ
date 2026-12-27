//! Recycle copy lists only after their owning submission completes.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

struct Pending<L, T> {
    submission: u64,
    lease: L,
    list: T,
}

impl<L, T> Ord for Pending<L, T> {
    fn cmp(&self, other: &Self) -> Ordering {
        // BinaryHeap is a max-heap. Keep the earliest submission at its head.
        other.submission.cmp(&self.submission)
    }
}
impl<L, T> PartialOrd for Pending<L, T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl<L, T> PartialEq for Pending<L, T> {
    fn eq(&self, other: &Self) -> bool {
        self.submission == other.submission
    }
}
impl<L, T> Eq for Pending<L, T> {}

pub(super) struct Pool<L, T> {
    pending: BinaryHeap<Pending<L, T>>,
    ready: Vec<T>,
}

impl<L, T> Pool<L, T> {
    pub(super) const fn new() -> Self {
        Self { pending: BinaryHeap::new(), ready: Vec::new() }
    }

    pub(super) fn keep(&mut self, submission: u64, lease: L, list: T) {
        self.pending.push(Pending { submission, lease, list });
    }

    pub(super) fn take(&mut self, finished: u64) -> Option<T> {
        while self.pending.peek().is_some_and(|entry| entry.submission <= finished) {
            let Pending { lease, list, .. } = self.pending.pop().expect("checked heap head");
            drop(lease);
            self.ready.push(list);
        }
        self.ready.pop()
    }
}

#[cfg(test)]
mod tests {
    use super::Pool;
    use std::cell::RefCell;

    struct Lease<'a>(&'a RefCell<Vec<u64>>, u64);
    impl Drop for Lease<'_> {
        fn drop(&mut self) {
            self.0.borrow_mut().push(self.1);
        }
    }

    #[test]
    fn only_completed_lists_release_leases_including_duplicate_and_unordered_ids() {
        let released = RefCell::new(Vec::new());
        let mut pool = Pool::new();
        for (submission, list) in [(9, 90), (2, 20), (6, 60), (2, 21)] {
            pool.keep(submission, Lease(&released, list), list);
        }
        assert_eq!(pool.take(1), None);
        assert!(released.borrow().is_empty());
        let mut same = [pool.take(2).unwrap(), pool.take(2).unwrap()];
        same.sort_unstable();
        assert_eq!(same, [20, 21]);
        assert_eq!(released.borrow().len(), 2);
        assert_eq!(pool.take(5), None);
        assert_eq!(pool.take(8), Some(60));
        assert_eq!(pool.take(9), Some(90));
        assert_eq!(pool.take(9), None);
        assert_eq!(released.borrow().len(), 4);
    }
}
