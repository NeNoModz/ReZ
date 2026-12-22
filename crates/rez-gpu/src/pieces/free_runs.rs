//! First-fit allocator for one geometry buffer. This module can also be
//! compiled standalone with rustc --edition=2024 -O --test free_runs.rs.
use std::collections::BTreeMap;

pub(crate) struct FreeRuns {
    runs: BTreeMap<u32, u32>,
    // Never smaller than the longest run. A full unsuccessful search learns
    // its exact length. Allocation can only shorten runs, and a release can
    // only lengthen the run it creates, including both neighbours.
    upper: u32,
    index: Option<Link>,
}

impl FreeRuns {
    pub(crate) fn new(units: u32, indexed: bool) -> Self {
        let mut out = Self::plain(units);
        if indexed { out.index = Some(insert(None, 0, units)); }
        out
    }
    #[cfg(test)]
    pub(crate) fn iter(&self) -> impl Iterator<Item=(&u32, &u32)> { self.runs.iter() }

    pub(crate) fn plain(units: u32) -> Self {
        Self { runs: BTreeMap::from([(0, units)]), upper: units, index: None }
    }

    pub(crate) fn take(&mut self, n: u32) -> Option<u32> {
        if n > self.upper {
            return None;
        }
        if let Some(root) = &mut self.index {
            let (start, len) = first(root, n)?;
            *root = remove(root.take(), start);
            self.runs.remove(&start);
            if len > n {
                *root = insert(root.take(), start + n, len - n);
                self.runs.insert(start + n, len - n);
            }
            return Some(start);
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
            if let Some(root) = &mut self.index { *root = remove(root.take(), a); }
            first = a;
            n += len;
        }
        if let Some(&len) = self.runs.get(&(first + n)) {
            self.runs.remove(&(first + n));
            if let Some(root) = &mut self.index { *root = remove(root.take(), (first + n)); }
            n += len;
        }
        self.runs.insert(first, n);
        if let Some(root) = &mut self.index { *root = insert(root.take(), first, n); }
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
        let mut free = FreeRuns::plain(12);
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
        let mut free = FreeRuns::plain(512);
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
                    let mut free = FreeRuns::plain(holes * 128);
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

type Link = Option<Box<Node>>;
struct Node {
    key: u32,
    len: u32,
    max: u32,
    height: u32,
    left: Link,
    right: Link,
}
fn height(n: &Link) -> u32 { n.as_ref().map_or(0, |n| n.height) }
fn maximum(n: &Link) -> u32 { n.as_ref().map_or(0, |n| n.max) }
impl Node {
    fn update(&mut self) {
        self.height = 1 + height(&self.left).max(height(&self.right));
        self.max = self.len.max(maximum(&self.left)).max(maximum(&self.right));
    }
}
fn left(mut n: Box<Node>) -> Box<Node> {
    let mut r = n.right.take().expect("AVL right child");
    n.right = r.left.take(); n.update(); r.left = Some(n); r.update(); r
}
fn right(mut n: Box<Node>) -> Box<Node> {
    let mut l = n.left.take().expect("AVL left child");
    n.left = l.right.take(); n.update(); l.right = Some(n); l.update(); l
}
fn balance(mut n: Box<Node>) -> Box<Node> {
    n.update();
    if height(&n.left) > height(&n.right) + 1 {
        let l = n.left.as_ref().unwrap();
        if height(&l.right) > height(&l.left) { n.left = n.left.take().map(left); }
        return right(n);
    }
    if height(&n.right) > height(&n.left) + 1 {
        let r = n.right.as_ref().unwrap();
        if height(&r.left) > height(&r.right) { n.right = n.right.take().map(right); }
        return left(n);
    }
    n
}
fn insert(n: Link, key: u32, len: u32) -> Link {
    let Some(mut n) = n else {
        return Some(Box::new(Node { key, len, max: len, height: 1, left: None, right: None }));
    };
    if key < n.key { n.left = insert(n.left.take(), key, len); }
    else if key > n.key { n.right = insert(n.right.take(), key, len); }
    else { n.len = len; }
    Some(balance(n))
}
fn remove(n: Link, key: u32) -> Link {
    let mut n = n?;
    if key < n.key { n.left = remove(n.left.take(), key); }
    else if key > n.key { n.right = remove(n.right.take(), key); }
    else {
        if n.left.is_none() { return n.right.take(); }
        if n.right.is_none() { return n.left.take(); }
        let mut next = n.right.as_ref().unwrap();
        while let Some(l) = &next.left { next = l; }
        n.key = next.key; n.len = next.len;
        n.right = remove(n.right.take(), n.key);
    }
    Some(balance(n))
}
fn first(n: &Link, need: u32) -> Option<(u32, u32)> {
    let n = n.as_ref()?;
    if n.max < need { return None; }
    // A nonempty subtree with maximum zero still qualifies for need=0.
    if n.left.is_some() && maximum(&n.left) >= need { return first(&n.left, need); }
    if n.len >= need { return Some((n.key, n.len)); }
    first(&n.right, need)
}

#[cfg(test)]
mod index_checks {
use super::*;
use std::ops::Deref;
pub(super) struct FreeRuns {
    map: BTreeMap<u32, u32>,
    indexed: bool,
    root: Link,
}
impl Deref for FreeRuns {
    type Target = BTreeMap<u32, u32>;
    fn deref(&self) -> &Self::Target { &self.map }
}
impl FreeRuns {
    pub(super) fn new(units: u32, indexed: bool) -> Self {
        let mut runs = Self { map: BTreeMap::new(), indexed, root: None };
        runs.insert(0, units); runs
    }
    pub(super) fn first_fit(&self, need: u32) -> Option<(u32, u32)> {
        if self.indexed { first(&self.root, need) }
        else { self.map.iter().find_map(|(&key, &len)| (len >= need).then_some((key, len))) }
    }
    pub(super) fn insert(&mut self, key: u32, len: u32) {
        self.map.insert(key, len);
        if self.indexed { self.root = insert(self.root.take(), key, len); }
    }
    pub(super) fn remove(&mut self, key: &u32) -> Option<u32> {
        let old = self.map.remove(key);
        if self.indexed { self.root = remove(self.root.take(), *key); }
        old
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check_tree(n: &Link, lo: Option<u32>, hi: Option<u32>) -> (u32, u32) {
        let Some(n) = n else { return (0, 0) };
        assert!(lo.is_none_or(|k| k < n.key) && hi.is_none_or(|k| n.key < k));
        let (lh, lm) = check_tree(&n.left, lo, Some(n.key));
        let (rh, rm) = check_tree(&n.right, Some(n.key), hi);
        assert!(lh.abs_diff(rh) <= 1);
        assert_eq!(n.height, 1 + lh.max(rh));
        assert_eq!(n.max, n.len.max(lm).max(rm));
        (n.height, n.max)
    }
    #[test]
    fn geometry_index_matches_ordered_map_through_insert_remove_and_zero_runs() {
        let mut runs = FreeRuns::new(0, true);
        let mut seed = 0x12345678u64;
        for step in 0..30000 {
            seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
            let key = (seed % 2048) as u32;
            if step % 3 == 0 { runs.remove(&key); }
            else { runs.insert(key, (seed >> 32) as u32 % 512); }
            for need in [0, 1, 64, 511, 512, u32::MAX] {
                let expected = runs.map.iter().find_map(|(&k, &n)| (n >= need).then_some((k, n)));
                assert_eq!(runs.first_fit(need), expected);
            }
            check_tree(&runs.root, None, None);
        }
    }
}

}
