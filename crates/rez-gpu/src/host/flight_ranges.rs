//! Generation-scoped numeric snapshots. Captured and invalidated under LINE only.
use std::{ops::Deref,sync::Arc};
type Pair=(Vec<(usize,usize)>,Vec<(usize,usize,usize)>);
pub(super) enum Capture { Owned(Pair), Shared(Arc<Pair>) }
impl Deref for Capture {
    type Target=Pair;
    fn deref(&self)->&Pair { match self { Self::Owned(p)=>p,Self::Shared(p)=>p } }
}
pub(super) struct Cache(Option<Arc<Pair>>);
impl Cache {
    pub(super) const fn new()->Self { Self(None) }
    pub(super) fn invalidate(&mut self) { self.0=None; }
    pub(super) fn capture(&mut self,a:&[(usize,usize)],b:&[(usize,usize,usize)],shared:bool)->Capture {
        if !shared { return Capture::Owned((a.to_vec(),b.to_vec())); }
        Capture::Shared(self.0.get_or_insert_with(|| Arc::new((a.to_vec(),b.to_vec()))).clone())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flight_snapshots_remain_immutable_across_publication_and_owner_zero() {
        let mut c=Cache::new();
        let old=c.capture(&[(1,5)],&[(0,1,5),(22,2,4)],true);
        let same=c.capture(&[],&[],true);
        assert_eq!(*old,*same);
        if let (Capture::Shared(a),Capture::Shared(b))=(&old,&same) { assert!(Arc::ptr_eq(a,b)); }else { panic!(); }
        c.invalidate();
        let new=c.capture(&[(8,9)],&[(77,8,9)],true);
        assert_eq!(old.0,vec![(1,5)]);
        assert_eq!(new.0,vec![(8,9)]);
        assert_eq!(c.capture(&[(3,4)],&[],false).0,vec![(3,4)]);
    }
}
