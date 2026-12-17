//! Numeric piece membership only. Plan/range ordering and clipping remain with caller.
use std::collections::HashMap;
#[derive(Default)]
pub(super) struct Pieces(HashMap<usize,Vec<u32>>);
impl Pieces {
    pub(super) fn new(keys:impl IntoIterator<Item=(usize,u32)>)->Self {
        let mut out=Self::default();
        for (copy,piece) in keys { out.0.entry(copy).or_default().push(piece); }
        for v in out.0.values_mut() { v.sort_unstable();v.dedup(); }
        out
    }
    pub(super) fn offsets(&self,copy:usize,first:u32,count:u32)->Offsets<'_> {
        let v=self.0.get(&copy).map_or(&[][..],Vec::as_slice);
        let a=v.partition_point(|&p|p<first);
        let end=u64::from(first)+u64::from(count);
        let b=v.partition_point(|&p|u64::from(p)<end);
        Offsets::Sparse(v[a..b].iter(),first)
    }
}
pub(super) enum Offsets<'a> { All(std::ops::Range<u32>), Sparse(std::slice::Iter<'a,u32>,u32) }
impl Iterator for Offsets<'_> {
    type Item=u32;
    fn next(&mut self)->Option<u32> { match self {Self::All(r)=>r.next(),Self::Sparse(r,first)=>r.next().map(|p|p-*first)} }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relay_sparse_preserves_range_order_duplicates_and_offset_selection() {
        let keys=vec![(2,9),(1,8),(1,3),(1,8),(1,9),(2,3),(1,u32::MAX)];
        let index=Pieces::new(keys.iter().copied());
        for (copy,first,count) in [(1,0,10),(2,3,7),(1,8,2),(99,0,10),(1,u32::MAX,1),(1,9,0)] {
            let old:Vec<_>=(0..count).filter(|p|keys.contains(&(copy,first+p))).collect();
            assert_eq!(index.offsets(copy,first,count).collect::<Vec<_>>(),old);
        }
    }
}
