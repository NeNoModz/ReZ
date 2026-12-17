//! Word-level operations on the existing kept-page bitset, with exact edge masks.
fn masks(page:u32,pages:u32)->impl Iterator<Item=(usize,u64)> {
    let end=u64::from(page+pages);let first=u64::from(page);
    (first/64..end.div_ceil(64)).filter_map(move |w| {
        let base=w*64;let a=first.max(base)-base;let b=end.min(base+64)-base;
        (a<b).then(||(w as usize,(u64::MAX<<a)&(u64::MAX>>(64-b))))
    })
}
pub(super) fn change(bits:&mut [u64],page:u32,pages:u32,set:bool)->u32 {
    let mut count=0;
    for (i,mask) in masks(page,pages) {
        if let Some(word)=bits.get_mut(i) {
            let changed=if set {!*word&mask}else {*word&mask};
            if set {*word|=mask;}else {*word&=!mask;}
            count+=changed.count_ones();
        }
    }
    count
}
pub(super) fn all(bits:&[u64],page:u32,pages:u32)->bool {
    masks(page,pages).all(|(i,mask)|bits.get(i).is_some_and(|w|*w&mask==mask))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pager_words_match_page_operations_for_partial_edges_missing_words_and_empty_ranges() {
        for size in [0,1,2,8] {for page in 0..140 {for pages in 0..100 {
            for set in [false,true] {
                let mut old=vec![0xaef0098312345678;size];let mut new=old.clone();let mut count=0;
                let expected_all=(page..page+pages).all(|p|old.get((p/64)as usize).is_some_and(|w|*w&(1u64<<(p%64))!=0));
                assert_eq!(all(&new,page,pages),expected_all);
                for p in page..page+pages {if let Some(w)=old.get_mut((p/64)as usize) {
                    let bit=1u64<<(p%64);let before=*w&bit!=0;
                    if set {*w|=bit;}else {*w&=!bit;}
                    count+=u32::from(before!=set);
                }}
                assert_eq!(change(&mut new,page,pages,set),count);assert_eq!(new,old);
            }
        }}}
        assert!(all(&[],u32::MAX,0));assert_eq!(change(&mut [],u32::MAX,0,true),0);
    }
}
