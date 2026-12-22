//! Synthetic CPU timings for scheduling and temporary barrier headers. No D3D
//! calls or live workers. Run with rustc --edition 2024 -O.
#[allow(dead_code)]
#[path = "../crates/rez-gpu/src/genesis/iii.rs"]
mod g3;
use std::{collections::VecDeque, hint::black_box as bb, sync::Arc, time::Instant};

fn measure(repeats: usize, mut run: impl FnMut(bool)) -> [u128; 2] {
    let mut samples = [[0; 9]; 2];
    for round in 0..9 {
        for side in 0..2 {
            let fast = (round + side) % 2;
            let start = Instant::now();
            for _ in 0..repeats {
                run(fast == 1);
            }
            samples[fast][round] = start.elapsed().as_nanos() / repeats as u128;
        }
    }
    samples.map(|mut times| {
        times.sort_unstable();
        times[4]
    })
}

type Job = Arc<usize>;

fn schedule(queue: &mut VecDeque<Job>, pending: &[Job], fast: bool) -> (Option<Job>, usize) {
    if fast {
        if g3::in_order(queue, pending, Arc::ptr_eq, |_| false) {
            return (queue.pop_front(), pending.len() - 1);
        }
        if g3::index_queue(queue, pending, Arc::ptr_eq) {
            return g3::promote(queue, pending, |v| Arc::as_ptr(v) as usize, |_| false);
        }
    }
    // The engine uses SmallVec with eight inline slots. Time a reserved
    // Vec here so this standalone test has no external dependencies.
    let mut out = Vec::with_capacity(pending.len());
    for r in pending {
        if let Some(i) = queue.iter().position(|v| Arc::ptr_eq(v, r)) {
            out.push(queue.remove(i).unwrap());
        }
    }
    let mut ordered = out.into_iter();
    let first = ordered.next();
    let remaining = ordered.len();
    for item in ordered.rev() {
        queue.push_front(item);
    }
    (first, remaining)
}

fn workers() {
    println!("Queue cloning + promotion + reinsertion, scan -> adaptive, median ns");
    for order in ["fifo", "near-fifo", "reverse", "shuffle"] {
        for n in [16, 32, 64, 128, 256, 512, 1024, 2048] {
            let jobs = (0..n).map(Arc::new).collect::<Vec<_>>();
            let mut pending = jobs.clone();
            let mut seed = 13u64;
            if order == "shuffle" {
                for i in 1..n {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    pending.swap(i, (seed >> 32) as usize % (i + 1));
                }
            } else if order == "reverse" {
                pending.reverse();
            } else if order == "near-fifo" {
                pending.swap(0, 1);
            }
            let mut queue = jobs.iter().cloned().collect::<VecDeque<_>>();
            let path = if g3::in_order(&queue, &pending, Arc::ptr_eq, |_| false) {
                "prefix"
            } else if g3::index_queue(&queue, &pending, Arc::ptr_eq) {
                "index"
            } else {
                "scan"
            };
            let mut expected = queue.clone();
            assert_eq!(
                schedule(&mut expected, &pending, false),
                schedule(&mut queue, &pending, true)
            );
            assert_eq!(queue, expected);
            let [a, b] = measure(30000 / n, |fast| {
                let mut queue = bb(&jobs).iter().cloned().collect::<VecDeque<_>>();
                bb(schedule(&mut queue, bb(&pending), fast));
                bb(queue);
            });
            println!("{order} n={n} {path}: {a} -> {b}");
        }
    }
}

fn headers() {
    println!("Temporary barrier group headers, heap -> adaptive, median ns");
    for n in [1, 2, 3, 4, 5, 8, 16, 256] {
        // Same 16-byte header size with an opaque payload address.
        let input: Vec<[u64; 2]> = (0..n).map(|i| [i as u64, 0x1000 + 64 * i as u64]).collect();
        let [a, b] = measure(200000 / n, |fast| {
            let input = bb(&input);
            let build = |k: usize| input[k];
            let consume = |groups: &[[u64; 2]]| {
                bb(groups);
            };
            if fast {
                g3::with_groups(input.len(), [0; 2], build, consume);
            } else {
                let mut groups = Vec::with_capacity(input.len());
                for k in 0..input.len() {
                    groups.push(build(k));
                }
                consume(&groups);
            }
        });
        println!("groups={n}: {a} -> {b}");
    }
}

fn main() {
    workers();
    headers();
}
