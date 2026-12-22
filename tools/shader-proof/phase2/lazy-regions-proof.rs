use std::cell::Cell;
use std::collections::HashSet;
thread_local! {static CONSOLE_BRANCHES: Cell<bool> = const {Cell::new(false)};}
#[derive(Clone,Copy)] enum Atom {Uniform(u32), Lane}
struct Bools;
impl Bools {fn support(&self, when: bool)->Vec<Atom>{if when {vec![Atom::Uniform(0)]}else{vec![Atom::Lane]}}}
#[derive(Clone,Copy)] enum LaneExit {Jump(usize),Branch{taken:usize,not_taken:usize,when:bool},End,Indirect}
struct Structured {exits:Vec<LaneExit>,wide:HashSet<usize>,bools:Bools,wave_any:Vec<Option<bool>>}
fn oracle(st: &Structured, every: bool) -> Option<Vec<(usize, Vec<bool>)>> {
    let n = st.exits.len();
    let mut succ: Vec<([usize; 2], u8)> = vec![([0, 0], 0); n];
    let mut branches: Vec<usize> = Vec::new();
    for (b, e) in st.exits.iter().enumerate() {
        match *e {
            LaneExit::Jump(t) => succ[b] = ([t, 0], 1),
            LaneExit::Branch { taken, not_taken, when } => {
                succ[b] = ([taken, not_taken], 2);
                if every
                    || !(st.wide.contains(&b)
                        || st.bools.support(when).iter().all(|a| matches!(a, Atom::Uniform(_))))
                {
                    branches.push(b);
                }
            }
            LaneExit::End => {}
            LaneExit::Indirect => return None,
        }
    }
    if branches.is_empty() {
        return Some(Vec::new());
    }
    // post-dominators (flat bitset: n * words u64s, zero allocations inside fixed-point loop)
    let words = n.div_ceil(64);
    let mut pdom = vec![u64::MAX; n * words];
    for b in 0..n {
        if succ[b].1 == 0 {
            let row = &mut pdom[b * words..(b + 1) * words];
            row.fill(0);
            row[b / 64] = 1u64 << (b % 64);
        }
    }
    let mut scratch = vec![0u64; words];
    let mut changed = true;
    while changed {
        changed = false;
        for b in (0..n).rev() {
            let (ts, cnt) = succ[b];
            if cnt == 0 {
                continue;
            }
            let t0 = ts[0] * words;
            scratch.copy_from_slice(&pdom[t0..t0 + words]);
            if cnt == 2 {
                let t1 = ts[1] * words;
                for w in 0..words {
                    scratch[w] &= pdom[t1 + w];
                }
            }
            scratch[b / 64] |= 1u64 << (b % 64);
            let row = &mut pdom[b * words..(b + 1) * words];
            if row != scratch.as_slice() {
                row.copy_from_slice(&scratch);
                changed = true;
            }
        }
    }
    let own = CONSOLE_BRANCHES.get();
    let mut regions = Vec::with_capacity(branches.len());
    let mut stack: Vec<usize> = Vec::new();
    for d in branches {
        let e = st.exits[d];
        // blocks reachable from the lane branch that do not post-dominate it
        let mut seen = vec![false; n];
        stack.clear();
        let (ds, dcnt) = succ[d];
        stack.extend_from_slice(&ds[..dcnt as usize]);
        let d_row = d * words;
        while let Some(b) = stack.pop() {
            if seen[b] || !(own && b == d) && (pdom[d_row + b / 64] >> (b % 64)) & 1 == 1 {
                continue;
            }
            seen[b] = true;
            let (bs, bcnt) = succ[b];
            stack.extend_from_slice(&bs[..bcnt as usize]);
        }
        // [`with_console_branches`]: a branch that is reached again that way closes a loop the
        // lanes go around on their own, so after the first round its own block holds only the
        // lanes still going around. What else is not whole depends on the side the console's
        // wave takes as soon as one lane asks for it ([`Structured::wave_any`]), carrying the
        // other lanes along masked. If that side stays in the loop (a loop each lane leaves on
        // its own), the lanes that left wait where the loop ends and the wave arrives there
        // whole, once. If it is the side that leaves the loop (lanes that step out and come
        // back: a `continue` with work, a `break` that may yet return), the console runs that
        // side's blocks once per round with every lane, but here only the lanes that asked
        // come, each in its own round: those blocks, as far as they lead back to the
        // branch, are not whole either.
        if own && seen[d] {
            seen[d] = true;
            let reach = |from: usize, inside: Option<&[bool]>, back: bool| {
                let mut r = vec![false; n];
                let mut stack = vec![from];
                while let Some(b) = stack.pop() {
                    if std::mem::replace(&mut r[b], true) || inside.is_some_and(|i| !i[b]) {
                        continue;
                    }
                    if back {
                        stack.extend((0..n).filter(|&q| {
                            let (qs, qcnt) = succ[q];
                            qs[..qcnt as usize].contains(&b)
                        }));
                    } else {
                        let (bs, bcnt) = succ[b];
                        stack.extend_from_slice(&bs[..bcnt as usize]);
                    }
                }
                r
            };
            let LaneExit::Branch { taken, not_taken, .. } = e else { unreachable!() };
            let sides = match st.wave_any.get(d).copied().flatten() {
                Some(true) => vec![taken],
                Some(false) => vec![not_taken],
                None => vec![taken, not_taken],
            };
            let before = reach(d, None, true);
            for side in sides {
                if seen[side] && reach(side, Some(&seen), false)[d] {
                    continue; // the wave's side is the loop itself
                }
                let after = reach(side, None, false);
                for b in 0..n {
                    seen[b] |= after[b] && before[b];
                }
            }
        }
        regions.push((d, seen));
    }
    Some(regions)
}
fn branch_regions(st: &Structured, every: bool) -> Option<Vec<(usize, Vec<bool>)>> {
    let n = st.exits.len();
    branch_regions_bits(st, every).map(|regions| regions.into_iter().map(|(d, r)| (d, (0..n).map(|b| r.contains(b)).collect())).collect())
}

/// Compact membership of a region. The bit for a block is its exact old
/// boolean membership; unused bits stay zero.
#[derive(Debug, PartialEq, Eq)]
struct RegionBits(Vec<u64>);

impl RegionBits {
    fn new(n: usize) -> Self { Self(vec![0; n.div_ceil(64)]) }
    #[inline] fn contains(&self, b: usize) -> bool {
        self.0.get(b / 64).is_some_and(|word| word & (1u64 << (b % 64)) != 0)
    }
    #[inline] fn insert(&mut self, b: usize) { self.0[b / 64] |= 1u64 << (b % 64); }
    fn union(&mut self, other: &Self) {
        debug_assert_eq!(self.0.len(), other.0.len());
        for (a, b) in self.0.iter_mut().zip(&other.0) { *a |= *b; }
    }
    /// Mark exactly the member blocks as no longer whole-wave.
    fn clear_members(&self, all: &mut [bool]) {
        debug_assert_eq!(self.0.len(), all.len().div_ceil(64));
        for (i, &bits) in self.0.iter().enumerate() {
            let mut word = bits;
            while word != 0 {
                let bit = word.trailing_zeros() as usize;
                all[i * 64 + bit] = false;
                word &= word - 1;
            }
        }
    }
}

fn branch_regions_bits(st: &Structured, every: bool) -> Option<Vec<(usize, RegionBits)>> {
    let plan = BranchRegionPlan::new(st, every)?;
    Some(plan.branches.iter().map(|&d| (d, plan.region(d).expect("selected branch"))).collect())
}

/// Immutable CFG and postdominator plan shared across on-demand region
/// traversals. No region membership is materialized until a caller asks
/// for that branch, so uniform branches need no per-region allocation.
struct BranchRegionPlan<'a> {
    st: &'a Structured,
    succ: Vec<([usize; 2], u8)>,
    branches: Vec<usize>,
    words: usize,
    pdom: Vec<u64>,
    own: bool,
    preds: Vec<Vec<usize>>,
}

impl<'a> BranchRegionPlan<'a> {
    fn new(st: &'a Structured, every: bool) -> Option<Self> {
        let n = st.exits.len();
        let mut succ: Vec<([usize; 2], u8)> = vec![([0, 0], 0); n];
        let mut branches: Vec<usize> = Vec::new();
        for (b, e) in st.exits.iter().enumerate() {
            match *e {
                LaneExit::Jump(t) => succ[b] = ([t, 0], 1),
                LaneExit::Branch { taken, not_taken, when } => {
                    succ[b] = ([taken, not_taken], 2);
                    if every
                        || !(st.wide.contains(&b)
                            || st.bools.support(when).iter().all(|a| matches!(a, Atom::Uniform(_))))
                    {
                        branches.push(b);
                    }
                }
                LaneExit::End => {}
                LaneExit::Indirect => return None,
            }
        }
        if branches.is_empty() {
            return Some(Self { st, succ, branches, words: 0, pdom: Vec::new(), own: false, preds: Vec::new() });
        }
        // post-dominators (flat bitset: n * words u64s, zero allocations inside fixed-point loop)
        let words = n.div_ceil(64);
        let mut pdom = vec![u64::MAX; n * words];
        for b in 0..n {
            if succ[b].1 == 0 {
                let row = &mut pdom[b * words..(b + 1) * words];
                row.fill(0);
                row[b / 64] = 1u64 << (b % 64);
            }
        }
        let mut scratch = vec![0u64; words];
        let mut changed = true;
        while changed {
            changed = false;
            for b in (0..n).rev() {
                let (ts, cnt) = succ[b];
                if cnt == 0 {
                    continue;
                }
                let t0 = ts[0] * words;
                scratch.copy_from_slice(&pdom[t0..t0 + words]);
                if cnt == 2 {
                    let t1 = ts[1] * words;
                    for w in 0..words {
                        scratch[w] &= pdom[t1 + w];
                    }
                }
                scratch[b / 64] |= 1u64 << (b % 64);
                let row = &mut pdom[b * words..(b + 1) * words];
                if row != scratch.as_slice() {
                    row.copy_from_slice(&scratch);
                    changed = true;
                }
            }
        }
        let own = CONSOLE_BRANCHES.get();
        let mut preds = vec![Vec::new(); n];
        if own {
            for (b, (ts, cnt)) in succ.iter().enumerate() {
                for &q in &ts[..*cnt as usize] { preds[q].push(b); }
            }
        }
        Some(Self { st, succ, branches, words, pdom, own, preds })
    }

    /// Region for a selected branch. This executes exactly the old
    /// reachability walk; no analysis facts enter the immutable graph.
    fn region(&self, d: usize) -> Option<RegionBits> {
        self.branches.binary_search(&d).ok()?;
        let Self { st, succ, words, pdom, own, preds, .. } = self;
        let (words, own) = (*words, *own);
        let n = succ.len();
        let e = st.exits[d];
        // blocks reachable from the lane branch that do not post-dominate it
        let mut seen = RegionBits::new(n);
        let mut stack = Vec::new();
        let (ds, dcnt) = succ[d];
        stack.extend_from_slice(&ds[..dcnt as usize]);
        let d_row = d * words;
        while let Some(b) = stack.pop() {
            if seen.contains(b) || !(own && b == d) && (pdom[d_row + b / 64] >> (b % 64)) & 1 == 1 {
                continue;
            }
            seen.insert(b);
            let (bs, bcnt) = succ[b];
            stack.extend_from_slice(&bs[..bcnt as usize]);
        }
        // [`with_console_branches`]: a branch that is reached again that way closes a loop the
        // lanes go around on their own, so after the first round its own block holds only the
        // lanes still going around. What else is not whole depends on the side the console's
        // wave takes as soon as one lane asks for it ([`Structured::wave_any`]), carrying the
        // other lanes along masked. If that side stays in the loop (a loop each lane leaves on
        // its own), the lanes that left wait where the loop ends and the wave arrives there
        // whole, once. If it is the side that leaves the loop (lanes that step out and come
        // back: a `continue` with work, a `break` that may yet return), the console runs that
        // side's blocks once per round with every lane, but here only the lanes that asked
        // come, each in its own round: those blocks, as far as they lead back to the
        // branch, are not whole either.
        if own && seen.contains(d) {
            seen.insert(d);
            let reach = |from: usize, inside: Option<&RegionBits>, back: bool| {
                let mut r = vec![false; n];
                let mut stack = vec![from];
                while let Some(b) = stack.pop() {
                    if std::mem::replace(&mut r[b], true) || inside.is_some_and(|i| !i.contains(b)) {
                        continue;
                    }
                    if back {
                        stack.extend_from_slice(&preds[b]);
                    } else {
                        let (bs, bcnt) = succ[b];
                        stack.extend_from_slice(&bs[..bcnt as usize]);
                    }
                }
                r
            };
            let LaneExit::Branch { taken, not_taken, .. } = e else { unreachable!() };
            let sides = match st.wave_any.get(d).copied().flatten() {
                Some(true) => vec![taken],
                Some(false) => vec![not_taken],
                None => vec![taken, not_taken],
            };
            let before = reach(d, None, true);
            for side in sides {
                if seen.contains(side) && reach(side, Some(&seen), false)[d] {
                    continue; // the wave's side is the loop itself
                }
                let after = reach(side, None, false);
                for b in 0..n {
                    if after[b] && before[b] { seen.insert(b); }
                }
            }
        }
        Some(seen)
    }
}

fn main(){
 let mut seed:u64=0x123456789abcdef;
 let mut rnd=||{seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);(seed>>32) as usize};
 let mut cases=0;
 for i in 0..6000 {
   let n=1+rnd()%149;
   let mut s=Structured{exits:vec![],wide:HashSet::new(),bools:Bools,wave_any:vec![]};
   for b in 0..n {s.exits.push(match rnd()%11 {0=>LaneExit::End,1..=3=>LaneExit::Jump(rnd()%n),4 if i%17==0=>LaneExit::Indirect,_=>LaneExit::Branch{taken:rnd()%n,not_taken:rnd()%n,when:rnd()%2==0}});if rnd()%5==0{s.wide.insert(b);}s.wave_any.push(match rnd()%3{0=>None,1=>Some(false),_=>Some(true)});}
   // Also exercise graphs without any exit, all loops, chains, and row tails.
   for own in [false,true] {CONSOLE_BRANCHES.set(own);for every in [false,true] {
      let a=oracle(&s,every);let b=branch_regions(&s,every);assert!(a==b,"graph {i}, n={n}, own={own}, every={every}");
      if let Some(plan)=BranchRegionPlan::new(&s,every) {
        let dense=a.as_ref().unwrap();
        for d in (0..n).rev() {
          let r=plan.region(d);let expected=dense.iter().find(|(branch,_)|*branch==d).map(|(_,r)|r);
          assert_eq!(r.is_some(),expected.is_some());
          if let (Some(r),Some(expected))=(r,expected){assert_eq!(Some(&r),plan.region(d).as_ref());for (i,&v) in expected.iter().enumerate(){assert_eq!(v,r.contains(i));}}
        }
      }else{assert!(a.is_none());}
      if let Some(regions)=branch_regions_bits(&s,every){let mut u=RegionBits::new(n);let mut expected=vec![false;n];let mut all=vec![true;n];for (idx,(_,r)) in regions.iter().enumerate(){if idx%3==0{u.union(r);r.clear_members(&mut all);for j in 0..n{expected[j]|=r.contains(j);}}}for j in 0..n{assert_eq!(expected[j],u.contains(j));assert_eq!(!expected[j],all[j]);}}
      cases+=1;
   }}
 }
 println!("exact region membership, order, and union matched {cases} cases");
}
