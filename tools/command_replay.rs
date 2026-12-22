//! Compile directly with rustc --edition 2024 -O. No D3D12 or game required.
#[allow(dead_code)]
#[path = "../crates/rez-gpu/src/barriers/plan.rs"]
mod barriers;
use barriers::*;
use std::{
    collections::HashMap,
    hint::black_box,
    io::Read,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
#[cfg(count_allocations)]
mod counter {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    struct Count;

    // SAFETY: identical layouts and pointers are forwarded to the system allocator.
    unsafe impl GlobalAlloc for Count {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            ALLOCS.fetch_add(1, Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, n: usize) -> *mut u8 {
            ALLOCS.fetch_add(1, Relaxed);
            unsafe { System.realloc(ptr, layout, n) }
        }
    }
    #[global_allocator]
    static HEAP: Count = Count;
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    Draw(u64, [u32; 4]),
    Indexed(u64, [u32; 3], i32, u32),
    Compute(u64, bool, [u32; 3], [u32; 3], [u32; 3]),
    Transition(u64, u64, [u32; 6], u32, bool),
    Lookup(u64, u64, [u32; 3], u32, u32, Option<u32>),
    Batch(u64, bool, Vec<Global>, Vec<Global>),
    Execute(u64, Vec<u64>),
    Signal(u64, u64, u64),
    Wait(u64, u64, u64),
}
use Event::*;

struct Fields<'a>(std::str::SplitAsciiWhitespace<'a>);
impl Fields<'_> {
    fn num<T: std::str::FromStr>(&mut self) -> Option<T> {
        self.0.next()?.parse().ok()
    }
    fn flag(&mut self) -> Option<bool> {
        match self.0.next()? {
            "0" => Some(false),
            "1" => Some(true),
            _ => None,
        }
    }
    fn arr<const N: usize>(&mut self) -> Option<[u32; N]> {
        let mut a = [0; N];
        for x in &mut a {
            *x = self.num()?
        }
        Some(a)
    }
    fn batch(&mut self, n: usize) -> Option<Vec<Global>> {
        if n > 262144 {
            return None;
        }
        (0..n)
            .map(|_| {
                Some(Global {
                    sync: self.arr()?,
                    access: self.arr()?,
                })
            })
            .collect()
    }
}
fn decode(line: &str) -> Option<Event> {
    let mut f = Fields(line.split_ascii_whitespace());
    let op = f.0.next()?;
    let id = f.num()?;
    let event = match op {
        "D" => Draw(id, f.arr()?),
        "I" => Indexed(id, f.arr()?, f.num::<u32>()? as i32, f.num()?),
        "C" => Compute(id, f.flag()?, f.arr()?, f.arr()?, f.arr()?),
        "T" => Transition(id, f.num()?, f.arr()?, f.num()?, f.flag()?),
        "L" => {
            let (r, shape, initial, index) = (f.num()?, f.arr()?, f.num()?, f.num()?);
            let result = match f.num::<u64>()? {
                u64::MAX => None,
                n => Some(u32::try_from(n).ok()?),
            };
            Lookup(id, r, shape, initial, index, result)
        }
        "B" => {
            let (on, n, m) = (f.flag()?, f.num()?, f.num()?);
            if m > n {
                return None;
            }
            Batch(id, on, f.batch(n)?, f.batch(m)?)
        }
        "E" => {
            let n = f.num::<usize>()?;
            if n > 1048576 {
                return None;
            }
            Execute(id, (0..n).map(|_| f.num()).collect::<Option<_>>()?)
        }
        "S" => Signal(id, f.num()?, f.num()?),
        "W" => Wait(id, f.num()?, f.num()?),
        _ => return None,
    };
    f.0.next().is_none().then_some(event)
}
fn parse(text: &str) -> Result<Vec<Event>, String> {
    let mut lines = text.lines();
    if lines.next() != Some("REZCPU1") {
        return Err("bad trace header".into());
    }
    let footer = lines.next_back().ok_or("missing footer")?;
    let mut events = Vec::new();
    for (i, line) in lines.enumerate() {
        if i >= 131072 {
            return Err("too many events".into());
        }
        events.push(decode(line).ok_or_else(|| format!("invalid event on line {}", i + 2))?);
    }
    if events.is_empty() || footer != format!("END {}", events.len()) {
        return Err("empty or incomplete trace".into());
    }
    Ok(events)
}

type Entry = (u64, [u32; 6], u32);
#[derive(Default)]
struct History {
    entries: Vec<Entry>,
    boxed: bool,
}
#[derive(Default)]
struct Scratch {
    history: HashMap<u64, History>,
    kept: Vec<Global>,
}
// No sorting by list or resource. A lookup may see only the recording prefix.
// Keep unrelated resources in each history to exercise the actual filtering.
fn run<const MODE: u8, const CHECK: bool>(events: &[Event], s: &mut Scratch) -> Result<(), String> {
    for history in s.history.values_mut() {
        history.entries.clear();
        history.boxed = false;
    }
    for (i, event) in events.iter().enumerate() {
        match event {
            &Transition(l, r, range, layout, _) => {
                let history = s.history.entry(l).or_default();
                history.entries.push((r, range, layout));
                history.boxed |= range[1] != 0;
            }
            &Lookup(l, r, shape, initial, index, want) => {
                let history = s.history.get(&l);
                let all = history.map_or(&[][..], |h| h.entries.as_slice());
                let entries = all
                    .iter()
                    .filter_map(|&(key, range, state)| (key == r).then_some((range, state)));
                let out = if MODE & 2 == 0 || all.len() <= 1 {
                    resolve_subresource_layout(shape, initial, entries, index)
                } else if history.is_some_and(|h| h.boxed) {
                    newest_boxed_layout(shape, initial, entries, index)
                } else {
                    newest_layout(shape, initial, entries, index)
                };
                if CHECK && out != want {
                    return Err(format!(
                        "event {i} list {l} layout {out:?}, expected {want:?}"
                    ));
                }
                black_box(out);
            }
            Batch(l, on, before, want) => {
                s.kept.clear();
                s.kept.extend_from_slice(before);
                if MODE & 1 != 0 {
                    compact_globals(&mut s.kept, *on)
                } else {
                    dedup_globals_with(&mut s.kept, *on)
                }
                if CHECK && s.kept != *want {
                    return Err(format!("event {i} list {l} ordered barrier mismatch"));
                }
                black_box(&s.kept);
            }
            &Compute(l, threads, asked, group, want) => {
                let out = if threads && !group.contains(&0) {
                    std::array::from_fn(|j| asked[j].div_ceil(group[j]))
                } else {
                    asked
                };
                if CHECK && out != want {
                    return Err(format!(
                        "event {i} list {l} dispatch {out:?}, expected {want:?}"
                    ));
                }
                black_box(out);
            }
            // Immutable inputs for this experiment. Compare independently
            // captured order and arguments with the optional second file.
            other => {
                black_box(other);
            }
        }
    }
    Ok(())
}
fn verify(events: &[Event]) -> Result<(), String> {
    run::<0, true>(events, &mut Scratch::default()).map_err(|e| format!("Alpha 2 {e}"))?;
    run::<1, true>(events, &mut Scratch::default()).map_err(|e| format!("barriers {e}"))?;
    run::<2, true>(events, &mut Scratch::default()).map_err(|e| format!("layout {e}"))?;
    run::<3, true>(events, &mut Scratch::default()).map_err(|e| format!("candidate {e}"))
}
fn compare(a: &[Event], b: &[Event]) -> Result<(), String> {
    if let Some(i) = a.iter().zip(b).position(|(x, y)| x != y) {
        return Err(format!("first trace difference at event {i}"));
    }
    if a.len() != b.len() {
        return Err("trace lengths differ".into());
    }
    Ok(())
}
fn bench(events: &[Event]) {
    let mut s = Scratch::default();
    let mut samples: [Vec<u128>; 4] = Default::default();
    let mut counts = [0; 4];
    // Big barrier groups cost much more than a draw. Avoid repeating
    // a quadratic worst case a thousand times just because it has few lines.
    let work = events.iter().fold(0usize, |sum, e| {
        sum.saturating_add(match e {
            Batch(_, _, b, _) => 1 + b.len().saturating_mul(b.len()) / 16,
            _ => 1,
        })
    });
    let loops = (100000 / work).clamp(1, 1000);
    for round in 0..10 {
        for side in 0..4 {
            let k = (side + round) % 4;
            let start = Instant::now();
            let alloc = ALLOCS.load(Relaxed);
            for _ in 0..loops {
                let trace = black_box(events);
                match k {
                    0 => run::<0, false>(trace, &mut s),
                    1 => run::<1, false>(trace, &mut s),
                    2 => run::<2, false>(trace, &mut s),
                    _ => run::<3, false>(trace, &mut s),
                }
                .unwrap()
            }
            counts[k] = (ALLOCS.load(Relaxed) - alloc) / loops;
            if round > 0 {
                samples[k].push(start.elapsed().as_nanos() / loops as u128);
            }
        }
    }
    println!("order: Alpha 2 | barriers | layout | both");
    if cfg!(count_allocations) {
        println!("warm allocations/trace {counts:?}");
    } else {
        let medians = samples.map(|mut times| {
            times.sort_unstable();
            times[4]
        });
        println!("median ns/trace {medians:?}");
    }
}

fn synthetic() -> Vec<Event> {
    let mut v = Vec::new();
    for l in 1..=64 {
        for j in 0..128u32 {
            let r = u64::from(j % 7);
            v.push(Transition(l, r, [j % 8, 0, 0, 0, 0, 0], j % 11, true));
            if j % 2 == 0 {
                let miss = j % 10 == 0;
                v.push(Lookup(
                    l,
                    r,
                    [8, 2, 1],
                    0,
                    if miss { 12 } else { j % 8 },
                    Some(if miss { 0 } else { j % 11 }),
                ));
            }
            if j % 4 == 0 {
                let before = (0..(2 + j / 4 % 12))
                    .map(|k| Global {
                        sync: [1 << (k % 8), 128],
                        access: [128, 128],
                    })
                    .collect::<Vec<_>>();
                let mut after = before.clone();
                dedup_globals_with(&mut after, true);
                v.push(Batch(l, true, before, after));
            }
        }
        v.push(Execute(1, vec![l]));
    }
    v
}
// Stress the extremes separately so a favorable mixed trace cannot hide them.
fn stress() -> Result<(), String> {
    for (name, size, index) in [
        ("one transition", 1, 0),
        ("latest hit", 128, 127),
        ("oldest hit", 128, 0),
        ("miss", 128, 128),
    ] {
        let mut events = Vec::new();
        for list in 1..=64 {
            for j in 0..size {
                events.push(Transition(
                    list,
                    u64::from(j % 5),
                    [j, 0, 0, 0, 0, 0],
                    j % 11,
                    true,
                ));
            }
            for _ in 0..128 {
                events.push(Lookup(
                    list,
                    u64::from(index % 5),
                    [129, 1, 1],
                    2,
                    index,
                    Some(if index < size { index % 11 } else { 2 }),
                ));
            }
            events.push(Execute(1, vec![list]));
        }
        println!("synthetic layout: {name}");
        verify(&events)?;
        bench(&events);
    }
    for (name, index, expected) in [("oldest boxed hit", 0, 0), ("boxed miss", 384, 256)] {
        let mut events = Vec::new();
        for list in 1..=64 {
            for j in 0..128 {
                let range = [j % 8, 1, j / 8, 1, 0, 2];
                events.push(Transition(list, 1, range, j, true));
            }
            for _ in 0..128 {
                events.push(Lookup(list, 1, [8, 32, 2], 256, index, Some(expected)));
            }
        }
        println!("synthetic layout: {name}");
        verify(&events)?;
        bench(&events);
    }
    for on in [false, true] {
        let g = Global {
            sync: [128, 128],
            access: [128, 128],
        };
        let events = vec![Batch(1, on, vec![g, g], vec![g]); 8192];
        println!("synthetic duplicate pairs, merge={on}");
        verify(&events)?;
        bench(&events);
    }
    Ok(())
}

fn read(path: &str) -> Result<Vec<Event>, String> {
    const LIMIT: u64 = 32 * 1024 * 1024;
    let mut text = String::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(LIMIT + 1).read_to_string(&mut text))
        .map_err(|e| e.to_string())?;
    if text.len() as u64 > LIMIT {
        return Err("oversized trace".into());
    }
    parse(&text)
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let events = match args.as_slice() {
        [] => {
            println!("synthetic workload");
            synthetic()
        }
        [arg] if arg == "--stress" => return stress(),
        [file] => read(file)?,
        [file, other] => {
            let a = read(file)?;
            compare(&a, &read(other)?)?;
            println!("exact event order and arguments match");
            a
        }
        _ => return Err("usage: command_replay [--stress | trace.rzc [comparison.rzc]]".into()),
    };
    verify(&events)?;
    let count = |predicate: fn(&Event) -> bool| events.iter().filter(|e| predicate(e)).count();
    println!(
        "verified {} events, {} barrier batches, {} layout lookups, {} dispatches, {} queue requests",
        events.len(),
        count(|e| matches!(e, Batch(..))),
        count(|e| matches!(e, Lookup(..))),
        count(|e| matches!(e, Compute(..))),
        count(|e| matches!(e, Execute(..) | Signal(..) | Wait(..)))
    );
    bench(&events);
    Ok(())
}

#[cfg(test)]
#[path = "../crates/rez-gpu/src/command_capture.rs"]
mod command_capture;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_writer_round_trip() {
        // A separate process owns the recorder's OnceLock and environment.
        let path = std::env::temp_dir().join(format!("rez-roundtrip-{}.rzc", std::process::id()));
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .env("REZ_COMMAND_TRACE", &path)
            .env("REZ_COMMAND_EVENTS", "10")
            .args(["--ignored", "--exact", "tests::writer_child"])
            .output()
            .unwrap();
        assert!(child.status.success());
        let a = read(path.to_str().unwrap()).unwrap();
        std::fs::remove_file(path).unwrap();
        verify(&a).unwrap();
        assert_eq!(a[1], Indexed(2, [10, 1, 5], -4, 3));
        assert_eq!(a[6], Execute(2, vec![1, 2, 1]));
        assert_eq!(a[7], Signal(2, 3, u64::MAX));
        assert_eq!(a[8], Wait(4, 3, u64::MAX));
        assert_eq!(a[9], Execute(4, vec![1]));
        for i in [2, 4, 5] {
            let mut b = a.clone();
            match &mut b[i] {
                Compute(_, _, _, _, out) => out[1] += 1,
                Lookup(_, _, _, _, _, result) => *result = Some(0),
                Batch(_, _, _, out) => out.clear(),
                _ => unreachable!(),
            }
            assert!(verify(&b).is_err());
        }
        for i in [0, 1, 3, 6, 7, 8] {
            let mut b = a.clone();
            b.swap(i, i + 1);
            assert!(compare(&a, &b).is_err());
        }
    }
    #[test]
    #[ignore]
    fn writer_child() {
        use command_capture as cap;
        cap::draw(1, &[6, 1, 1, 0]);
        cap::draw(2, &[10, 1, 5, (-4i32) as u32, 3]);
        cap::dispatch(2, true, [17, 16, 1], [8, 8, 1], [3, 2, 1]);
        cap::transition(1, 0x1000, [u32::MAX, 0, 0, 0, 0, 0], 6, true);
        cap::lookup(1, 0x1000, [4, 1, 1], 2, 2, Some(6));
        cap::barriers(2, true, &[FULL, FULL], &[FULL]);
        cap::execute(0x111, &[1, 2, 1]);
        cap::fence('S', 0x111, 0x333, u64::MAX);
        cap::fence('W', 0x222, 0x333, u64::MAX);
        cap::execute(0x222, &[1]);
        assert!(!cap::enabled());
    }
    #[test]
    fn scope_and_ranges() {
        let mut a = vec![
            Transition(1, 1, [u32::MAX, 0, 0, 0, 0, 0], 5, true),
            Transition(2, 1, [0; 6], 3, true),
            Transition(1, 2, [0; 6], 4, true),
            Lookup(1, 1, [4, 2, 2], 9, 0, Some(5)),
            Transition(1, 1, [1, 2, 1, 1, 1, 1], 7, false),
            Lookup(1, 1, [4, 2, 2], 9, 13, Some(7)),
            Lookup(1, 1, [4, 2, 2], 9, 15, Some(5)),
            Lookup(1, 1, [u32::MAX, 2, 1], 9, 0, None),
            Lookup(1, 1, [0, 1, 1], 9, 0, None),
            Lookup(1, 1, [4, 2, 2], 9, 16, None),
            Lookup(3, 1, [4, 2, 2], 9, 0, Some(9)),
            Compute(1, true, [9, 2, 3], [0, 1, 1], [9, 2, 3]),
        ];
        verify(&a).unwrap();
        a.swap(0, 3);
        assert!(verify(&a).is_err());
    }
    #[test]
    fn invalid_traces() {
        for line in [
            "",
            "X 1",
            "D 1 1 1 2",
            "I 1 1 1 1 4294967296 0",
            "L 1 1 1 1 1 1 1 4294967296",
            "W 1 2 3 4",
            "B 1 2 1 0",
            "B 1 1 999999999 2",
            "E 1 2 1",
        ] {
            assert!(parse(&format!("REZCPU1\n{line}\nEND 1\n")).is_err());
        }
        assert!(parse("REZCPU1\nS 1 2 3\n").is_err());
        assert!(parse("REZCPU1\nS 1 2 3\nEND 2").is_err());
    }
    #[test]
    fn layout_differential() {
        let mut seed = 923872u64;
        let mut next = |n: u32| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 32) as u32 % n
        };
        let mut history = vec![];
        for _ in 0..1000 {
            history.clear();
            let shape = [1 + next(12), 1 + next(6), 1 + next(3)];
            let total = shape.iter().product::<u32>();
            for _ in 0..64 {
                let sub = match next(20) {
                    0 => [u32::MAX, 0, 0, 0, 0, 0],
                    1..=8 => [next(total), 0, 0, 0, 0, 0],
                    _ => [next(12), 1 + next(6), next(6), next(4), next(3), next(3)],
                };
                history.push((sub, next(32)));
                let index = next(total + 1);
                assert_eq!(
                    resolve_subresource_layout(shape, 17, history.iter().copied(), index),
                    newest_boxed_layout(shape, 17, history.iter().copied(), index)
                );
            }
        }
    }

    #[test]
    fn newest_layout_reuses_coordinates_across_boxed_ranges() {
        let history = [
            ([u32::MAX, 0, 0, 0, 0, 0], 1),
            ([0, u32::MAX, 0, u32::MAX, 0, u32::MAX], 2),
            ([2, 1, 1, u32::MAX, 1, u32::MAX], 3),
            ([7, 0, 0, 0, 0, 0], 4),
            ([0, 1, 0, 0, 0, 1], 5),
        ];
        for shape in [[3, 2, 2], [0, 2, 2], [1, 0, 2], [1, 2, 0], [u32::MAX, 2, 1]] {
            for index in 0..=12 {
                assert_eq!(
                    newest_boxed_layout(shape, 0, history.into_iter(), index),
                    resolve_subresource_layout(shape, 0, history, index),
                );
            }
        }
    }
    #[test]
    fn compact_against_composite_masks() {
        let mut seed = 8735u64;
        let mut word = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 32) as u32
        };
        for n in [2, 3, 7, 8, 32, 63, 64, 65] {
            for _ in 0..500 {
                let mut a = Vec::new();
                for _ in 0..n {
                    let mut g = Global {
                        sync: [word() & 0x1fff, word() & 0x1fff],
                        access: [word() & 0xff, word() & 0xff],
                    };
                    if word() % 10 == 0 {
                        g.sync[0] |= SYNC_SPLIT;
                    }
                    if word() % 8 == 0 {
                        g.access[1] = ACCESS_NO_ACCESS;
                    }
                    if word() % 6 == 0 {
                        g.access[0] = ACCESS_COMMON;
                    }
                    a.push(g);
                }
                let mut b = a.clone();
                dedup_globals_with(&mut a, true);
                compact_globals(&mut b, true);
                assert_eq!(a, b);
            }
        }
    }

    #[test]
    fn ordered_barriers() {
        let mut seed = 537u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 32) as usize % n
        };

        for n in [0, 1, 2, 3, 4, 8, 16, 32, 64, 65] {
            for _ in 0..3000 {
                let mut v = vec![];
                for i in 0..n {
                    let mut pair =
                        || [1, 2, 4, 8, 16, 32, 64, 128, 512, 4096, 0, 0x80000000][next(12)];
                    let g = Global {
                        sync: [pair(), pair()],
                        access: [pair(), pair()],
                    };
                    v.push(match next(50) {
                        0 => FULL,
                        1..=10 if i > 0 => v[next(i)],
                        _ => g,
                    });
                }
                for on in [false, true] {
                    let mut a = v.clone();
                    let mut b = v.clone();
                    dedup_globals_with(&mut a, on);
                    compact_globals(&mut b, on);
                    assert_eq!(a, b);
                }
            }
        }
        let split = Global {
            sync: [SYNC_SPLIT, 1],
            access: [0, 0],
        };
        for n in [1024, 1025] {
            let mut v = vec![FULL; n];
            v[7] = split;
            v[n - 2] = split;
            compact_globals(&mut v, true);
            assert_eq!(v, vec![FULL, split, split]);
        }
    }
}
