//! Immutable overlap reporting. Results retain original ordinals, never address order.
#[derive(Default)]
pub(super) struct Index { ranges: Vec<(usize, usize, usize)>, max: Vec<usize> }
impl Index {
    pub(super) fn new(ranges: impl IntoIterator<Item=(usize,usize,usize)>) -> Self {
        let mut ranges: Vec<_> = ranges.into_iter().collect();
        ranges.sort_unstable_by_key(|r| r.0);
        let mut high=0;
        let max=ranges.iter().map(|r| { high=high.max(r.1); high }).collect();
        Self { ranges, max }
    }
    pub(super) fn meeting(&self, from:usize,to:usize) -> Vec<usize> {
        let mut end=self.ranges.partition_point(|r| r.0<to);
        let mut out=Vec::new();
        while end>0 && self.max[end-1]>from {
            end-=1;
            let (_,b,n)=self.ranges[end];
            if from<b { out.push(n); }
        }
        out.sort_unstable(); out.dedup(); out
    }
}
pub(super) enum Candidates { All(std::ops::Range<usize>), Found(std::vec::IntoIter<usize>) }
impl Iterator for Candidates {
    type Item=usize;
    fn next(&mut self)->Option<usize> { match self { Self::All(r)=>r.next(), Self::Found(r)=>r.next() } }
}
pub(super) fn candidates(index:Option<&Index>,len:usize,a:usize,b:usize)->Candidates {
    match index { Some(i)=>Candidates::Found(i.meeting(a,b).into_iter()),None=>Candidates::All(0..len) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn planner_index_preserves_original_ordinals_for_arbitrary_intervals() {
        let mut seed=918273u64;
        for _ in 0..1000 {
            let mut ranges=Vec::new();
            for n in 0..150 {
                seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;
                ranges.push(((seed%512) as usize,((seed>>16)%512) as usize,n));
                if n%5==0 { ranges.push((0,512,n)); }
            }
            let index=Index::new(ranges.iter().copied());
            for q in 0..50 {
                let a=q*11;let b=(q*37)%600;
                let mut old:Vec<_>=ranges.iter().filter_map(|&(x,y,n)|(x<b && a<y).then_some(n)).collect();
                old.sort_unstable();old.dedup();
                assert_eq!(index.meeting(a,b),old);
            }
        }
    }
}
