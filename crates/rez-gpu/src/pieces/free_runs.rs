//! Exact first-fit search over the authoritative address-ordered free map.
//! The optional AVL summary owns only numeric metadata, never GPU resources.
use std::collections::BTreeMap;
use std::ops::Deref;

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
