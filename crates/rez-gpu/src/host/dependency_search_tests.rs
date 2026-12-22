use super::*;
fn touch(seed: usize, indexed: bool) -> Touch {
    let mut t=Touch { from:(seed%9) as u64,rt_read:seed%5==0,rt_write:seed%11==0,..Touch::default() };
    for key in 0..24 {
        if (seed+key*3)%7!=0 { t.textures.insert(key,TexUse { write:(key+seed)%3==0,bracket:(key+seed)%5==0 }); }
    }
    t.reads.insert(seed%4,TouchRanges::One((seed%15,seed%15+4)));
    if seed%2==0 { t.writes.insert(seed%4,TouchRanges::One((2,18))); }
    if seed%3==0 { t.card.insert(seed%4); }
    if seed%7==0 { t.fills.insert(seed%4); }
    t.index_brackets(indexed); t
}
#[test]
fn dependency_search_reverse_and_bracket_subset_match_complete_forward_results() {
    let mut seed=0x8293a2u64;
    for _ in 0..20000 {
        seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;
        let value=seed as usize;
        let base=touch(value%100,false);
        let indexed=touch(value%100,true);
        let a=touch((value>>8)%100,false);let b=touch((value>>16)%100,false);
        let ai=touch((value>>8)%100,true);let bi=touch((value>>16)%100,true);
        let unknown=value%3==0;
        let flights=[(3,Some(&a)),(7,if unknown {None}else {Some(&b)}),(11,Some(&b))];
        let fast=[(3,Some(&ai)),(7,if unknown {None}else {Some(&bi)}),(11,Some(&bi))];
        let waited=(value%14) as u64;let floor=((value>>5)%14) as u64;
        for queue in [crate::queues::GRAPHICS,crate::queues::COMPUTE] {
            let expected=across_linear(queue,&base,&flights,waited,floor);
            assert_eq!(across_reverse(&base,&flights,waited,floor),expected);
            assert_eq!(across_linear(queue,&indexed,&fast,waited,floor),expected);
            assert_eq!(across_reverse(&indexed,&fast,waited,floor),expected);
        }
        assert_eq!(untold(&base,&b),untold(&indexed,&bi));
        assert_eq!(bracketed(&base,&a,floor),bracketed(&indexed,&ai,floor));
    }
}

#[test]
fn dependency_search_sparse_hazards_unknown_flights_and_title_marks() {
    use super::flight_metadata_tests::sample_touch;
    let shapes:Vec<_>=std::iter::once(None).chain((0..13).map(|k|Some(sample_touch(k,2)))).collect();
    let indexed:Vec<_>=std::iter::once(None).chain((0..13).map(|k| {
        let mut t=sample_touch(k,2);t.index_brackets(true);Some(t)
    })).collect();
    for kind in 0..13 {
        let current=sample_touch(kind,0);
        let mut current_indexed=sample_touch(kind,0);current_indexed.index_brackets(true);
        for a in 0..shapes.len() { for b in 0..shapes.len() {
            let before=[(3,shapes[a].as_ref()),(7,shapes[b].as_ref())];
            let after=[(3,indexed[a].as_ref()),(7,indexed[b].as_ref())];
            for waited in [0,2,3,5,7,9] { for floor in [0,2,3,5,7,9] {
                let expected=across_linear(crate::queues::GRAPHICS,&current,&before,waited,floor);
                assert_eq!(across_reverse(&current,&before,waited,floor),expected);
                assert_eq!(across_reverse(&current_indexed,&after,waited,floor),expected);
            }}
        }}
    }
}
