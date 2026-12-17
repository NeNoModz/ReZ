//! Numeric allocation ranges only. Original append order wins on overlaps.
use std::collections::BTreeMap;
use super::UploadBlock;
#[derive(Default)]
pub(super) struct UploadIndex { ranges:BTreeMap<u64,(u64,usize)>, recorded:usize, invalid:bool }
impl UploadIndex {
    pub(super) fn clear(&mut self) { *self=Self::default(); }
    pub(super) fn record(&mut self,index:usize,start:u64,len:u64) {
        if self.invalid || index!=self.recorded { self.invalid=true;return; }
        let Some(end)=start.checked_add(len) else { self.invalid=true;return; };
        if len==0 || self.ranges.range(..=start).next_back().is_some_and(|(_, &(b,_))| b>start)
            || self.ranges.range(start..end).next().is_some() { self.invalid=true;return; }
        self.ranges.insert(start,(end,index));self.recorded+=1;
    }
    pub(super) fn find(&self,blocks:&[UploadBlock],address:u64)->Option<usize> {
        if !self.invalid && self.recorded==blocks.len() {
            return self.ranges.range(..=address).next_back()
                .and_then(|(_, &(end,i))|(address<end).then_some(i));
        }
        blocks.iter().position(|b|b.start<=address && address-b.start<b.len)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upload_index_matches_first_match_over_replay_reset_overlaps_and_overflow() {
        let mut index=UploadIndex::default();let mut blocks=Vec::new();
        for (start,len) in [(500,10),(1,50),(300,80),(700,30),(30,30),(u64::MAX-1,8)] {
            index.record(blocks.len(),start,len);blocks.push(UploadBlock {start,len,copy:None});
            for a in (0..800).chain([u64::MAX-2,u64::MAX-1,u64::MAX]) {
                assert_eq!(index.find(&blocks,a),blocks.iter().position(|b| b.start<=a && a-b.start<b.len));
            }
        }
        index.clear();blocks.clear();
        index.record(0,100,20);blocks.push(UploadBlock {start:100,len:20,copy:None});
        assert_eq!(index.find(&blocks,110),Some(0));
        assert_eq!(index.find(&blocks,120),None);
        // An unindexed append must fall back, including a partial last tail.
        blocks.push(UploadBlock {start:200,len:20,copy:None});
        assert_eq!(index.find(&blocks,210),Some(1));
    }
}
