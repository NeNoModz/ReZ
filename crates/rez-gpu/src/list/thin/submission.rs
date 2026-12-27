//! Scheduling helpers. Call with READY held. Only the translation
//! order changes, never the submission slots.
use std::collections::{HashMap, VecDeque};

/// Extract a large batch in priority order while walking the ready queue
/// once. Repeated submission slots keep the original ordered scan.
pub(super) fn take_large_batch<T: Clone>(
    queue: &mut VecDeque<T>,
    pending: &[T],
    identity: impl Fn(&T) -> usize,
    done: impl Fn(&T) -> bool,
) -> Option<Vec<T>> {
    if pending.len() < 8 || queue.len() < 32 {
        return None;
    }
    let mut positions = HashMap::with_capacity(pending.len());
    for (priority, recording) in pending.iter().enumerate() {
        if positions.insert(identity(recording), priority).is_some() {
            return None;
        }
    }
    let mut found = vec![None; pending.len()];
    queue.retain(|recording| {
        let Some(&priority) = positions.get(&identity(recording)) else { return true };
        if done(&pending[priority]) || found[priority].is_some() {
            return true;
        }
        found[priority] = Some(recording.clone());
        false
    });
    Some(found.into_iter().flatten().collect())
}

/// Recognize a ready prefix with up to four independent adjacent pairs in
/// the wrong order. Delay mutation until every identity and completion check
/// passes, so a miss can safely use the existing general-purpose promotion.
#[inline]
pub(super) fn ordered_prefix<T>(
    queue: &mut VecDeque<T>,
    pending: &[T],
    same: impl Fn(&T, &T) -> bool,
    done: impl Fn(&T) -> bool,
) -> bool {
    if pending.is_empty() || pending.len() > queue.len() {
        return false;
    }
    let mut swaps = [0usize; 4];
    let mut count = 0;
    let mut i = 0;
    while i < pending.len() {
        if same(&queue[i], &pending[i]) {
            if done(&pending[i]) {
                return false;
            }
            i += 1;
            continue;
        }
        if count == swaps.len()
            || i + 1 == pending.len()
            || !same(&queue[i + 1], &pending[i])
            || !same(&queue[i], &pending[i + 1])
            || done(&pending[i])
            || done(&pending[i + 1])
        {
            return false;
        }
        swaps[count] = i;
        count += 1;
        i += 2;
    }
    for &i in &swaps[..count] {
        queue.swap(i, i + 1);
    }
    true
}

/// Under early priority all these recordings are closed and required.
/// A worker taking one cannot yield it back to READY (see handoff). Once
/// a recording is absent under the lock we need not search for it again
/// during this drain. A timeout still retries the original full scan.
#[inline]
pub(super) fn claim_next<T>(
    queue: &mut VecDeque<T>,
    pending: &[T],
    cursor: &mut usize,
    same: impl Fn(&T, &T) -> bool,
    done: impl Fn(&T) -> bool,
) -> Option<T> {
    if queue.is_empty() {
        return None;
    }
    while let Some(rec) = pending.get(*cursor) {
        *cursor += 1;
        if !done(rec)
            && let Some(pos) = queue.iter().position(|item| same(item, rec))
        {
            return queue.remove(pos);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_batch_matches_the_original_priority_scan() {
        for seed in 0..512 {
            let mut pending: Vec<usize> = (0..40).collect();
            pending.rotate_left(seed % 40);
            let done = |n: &usize| (n * 5 + seed) % 17 == 0;
            let mut ready = (0..64).filter(|i| (i + seed) % 4 != 0).collect::<VecDeque<_>>();
            let roll = seed % ready.len();
            ready.rotate_left(roll);
            let mut original = ready.clone();
            let expected = pending.iter().filter_map(|item| {
                if done(item) {
                    return None;
                }
                let i = original.iter().position(|r| r == item)?;
                original.remove(i)
            }).collect::<Vec<_>>();
            assert_eq!(take_large_batch(&mut ready, &pending, |x| *x, done), Some(expected));
            assert_eq!(ready, original);
        }
        let mut ready = (0..64).collect::<VecDeque<_>>();
        let original = ready.clone();
        assert_eq!(take_large_batch(&mut ready, &[0, 1, 2, 3, 4, 5, 6, 5], |x| *x, |_| false), None);
        assert_eq!(ready, original);
    }

    #[test]
    fn prefix_commit_or_unchanged_fallback() {
        let mut queue: VecDeque<_> = (0..32).collect();
        queue.rotate_left(30);
        let original = queue.clone();
        let mut pending: Vec<_> = queue.iter().copied().take(24).collect();
        pending.reverse();
        assert!(!ordered_prefix(
            &mut queue,
            &pending,
            usize::eq,
            |_| panic!("unexpected completion load")
        ));
        assert_eq!(queue, original);
        pending.reverse();
        for index in [1, 4, 12, 22] {
            pending.swap(index, index + 1);
        }
        for finished in 0..24 {
            assert!(!ordered_prefix(&mut queue, &pending, usize::eq, |r| *r == pending[finished]));
            assert_eq!(queue, original);
        }
        pending.swap(18, 19);
        assert!(!ordered_prefix(&mut queue, &pending, usize::eq, |_| false));
        assert_eq!(queue, original);
        pending.swap(18, 19);
        assert!(ordered_prefix(&mut queue, &pending, usize::eq, |_| false));
        assert!(
            queue
                .iter()
                .eq(pending.iter().chain(original.iter().skip(24)))
        );
    }

    #[test]
    fn prefix_handles_duplicates_and_unrelated_work() {
        for mut n in 0..4usize.pow(6) {
            let mut pending = [0usize; 6];
            for item in &mut pending {
                *item = n % 4;
                n /= 4;
            }
            let mut q = VecDeque::from([0, 1, 2, 0, 1, 3, 9, 8]);
            let original = q.clone();
            if ordered_prefix(&mut q, &pending, usize::eq, |_| false) {
                assert!(q.iter().eq(pending.iter().chain([9, 8].iter())));
            } else {
                assert_eq!(q, original);
            }
        }
    }

    #[test]
    fn priority_cursor_matches_rescan_while_workers_steal() {
        for seed in 0..512usize {
            let n = 16 + seed % 64;
            let mut pending = (0..n).collect::<Vec<_>>();
            pending.rotate_left(seed % n);
            pending.extend(0..4); // Duplicate submission slots.
            let mut a: VecDeque<_> = (0..n + 9).filter(|i| (i + seed) % 5 != 0).collect();
            a.rotate_left(seed % a.len());
            let mut b = a.clone();
            let mut cursor = 0;
            let mut finished = vec![false; n + 9];
            let mut turn = seed;
            loop {
                // Other workers can take work, finish it, or submit unrelated work.
                if !a.is_empty() && turn % 3 != 0 {
                    let pos = turn % a.len();
                    let task = a.remove(pos).unwrap();
                    assert_eq!(b.remove(pos), Some(task));
                    if turn % 2 == 0 && task < n {
                        finished[task] = true;
                    }
                }
                if turn % 4 == 0 {
                    a.push_front(n + turn);
                    b.push_front(n + turn);
                }
                let expected = pending.iter().filter(|&&i| !finished[i]).find_map(|i| {
                    let pos = a.iter().position(|item| item == i)?;
                    a.remove(pos)
                });
                let got = claim_next(&mut b, &pending, &mut cursor, usize::eq, |i| finished[*i]);
                assert_eq!(got, expected);
                assert_eq!(a, b);
                let Some(task) = got else { break };
                finished[task] = true;
                turn += 1;
            }
        }
    }
}
