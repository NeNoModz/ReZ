//! Standalone, synthetic scheduler differential. No live workers or D3D.
//! Times include Arc queue construction, promotion, inline draining,
//! and cleanup. A reserved Vec models the G3 SmallVec scan fallback.
//! rustc --edition 2024 -O tools/genesis_iv_submission.rs
#![allow(dead_code)]
#[path = "../crates/rez-gpu/src/genesis/iii.rs"]
mod g3;
#[path = "../crates/rez-gpu/src/list/thin/submission.rs"]
mod submission;
use std::{
    collections::VecDeque,
    hint::black_box as bb,
    sync::{
        Arc,
        atomic::{
            AtomicBool,
            Ordering::{Acquire, Release},
        },
    },
    time::Instant,
};

struct Job {
    id: usize,
    finished: AtomicBool,
}
type Task = Arc<Job>;

fn done(r: &Task) -> bool {
    r.finished.load(Acquire)
}

fn promote(queue: &mut VecDeque<Task>, pending: &[Task], iv: bool) -> (Option<Task>, usize) {
    if g3::in_order(queue, pending, Arc::ptr_eq, done)
        || (iv && submission::ordered_prefix(queue, pending, Arc::ptr_eq, done))
    {
        return (queue.pop_front(), pending.len() - 1);
    }
    if g3::index_queue(queue, pending, Arc::ptr_eq) {
        return g3::promote(queue, pending, |r| Arc::as_ptr(r) as usize, done);
    }
    let mut ordered = Vec::with_capacity(pending.len());
    for r in pending {
        if !done(r)
            && let Some(pos) = queue.iter().position(|item| Arc::ptr_eq(item, r))
        {
            ordered.push(queue.remove(pos).unwrap());
        }
    }
    let mut ordered = ordered.into_iter();
    let first = ordered.next();
    let remaining = ordered.len();
    for job in ordered.rev() {
        queue.push_front(job);
    }
    (first, remaining)
}

#[derive(Debug, PartialEq)]
struct Outcome {
    wake: usize,
    inline: Vec<usize>,
    remaining: Vec<usize>,
    in_flight: Vec<usize>,
}

struct Batch {
    jobs: Vec<Task>,
    pending: Vec<Task>,
}

impl Batch {
    fn new(n: usize, shape: &str) -> Self {
        let jobs: Vec<_> = (0..n + 3)
            .map(|id| {
                Arc::new(Job {
                    id,
                    finished: AtomicBool::new(false),
                })
            })
            .collect();
        let mut pending = jobs[..n].to_vec();
        match shape {
            "fifo" => (),
            "near" => pending.swap(0, 1),
            "pairs" => {
                for i in [0, 2, n - 4, n - 2] {
                    pending.swap(i, i + 1);
                }
            }
            "reverse" => pending.reverse(),
            "duplicate" => pending.extend_from_within(..4),
            _ => unreachable!(),
        }
        Self { jobs, pending }
    }

    fn execute(&self, iv: bool, busy: usize, drain: bool) -> Outcome {
        for r in &self.jobs {
            r.finished.store(false, Release);
        }
        let mut queue: VecDeque<_> = self.jobs.iter().skip(busy).cloned().collect();
        let mut pending = self.pending.clone();
        let (first, wake) = promote(&mut queue, &pending, iv);
        let mut inline = Vec::with_capacity(pending.len());
        let mut run = |job: Task| {
            inline.push(job.id);
            job.finished.store(true, Release);
        };
        if let Some(first) = first {
            run(first);
        }
        if drain {
            if iv && pending.len() >= 8 {
                let mut cursor = 0;
                while let Some(job) =
                    submission::claim_next(&mut queue, &pending, &mut cursor, Arc::ptr_eq, done)
                {
                    run(job);
                }
                pending.retain(|r| !done(r));
            } else {
                loop {
                    pending.retain(|r| !done(r));
                    let mut claimed = None;
                    for rec in &pending {
                        if let Some(pos) = queue.iter().position(|r| Arc::ptr_eq(r, rec)) {
                            claimed = queue.remove(pos);
                            break;
                        }
                    }
                    let Some(job) = claimed else { break };
                    run(job);
                }
            }
        }
        Outcome {
            wake,
            inline,
            remaining: queue.iter().map(|job| job.id).collect(),
            in_flight: pending.iter().map(|job| job.id).collect(),
        }
    }
}

#[test]
fn full_schedule_agrees_with_g3() {
    for n in [8, 15, 16, 64, 255, 256, 257, 512] {
        for shape in ["fifo", "near", "pairs", "reverse", "duplicate"] {
            let batch = Batch::new(n, shape);
            for busy in [0, 1, 4, n] {
                for drain in [false, true] {
                    assert_eq!(
                        batch.execute(false, busy, drain),
                        batch.execute(true, busy, drain)
                    );
                }
            }
        }
    }
}

fn main() {
    println!("Synthetic scheduler, with setup and cleanup, median ns  G3 -> G4");
    for (shape, busy, drain) in [
        ("fifo", 0, false),
        ("near", 0, false),
        ("pairs", 0, false),
        ("reverse", 0, false),
        ("near", 0, true),
        ("fifo", 4, true),
    ] {
        for n in [16, 64, 256, 512] {
            let batch = Batch::new(n, shape);
            assert_eq!(
                batch.execute(false, busy, drain),
                batch.execute(true, busy, drain)
            );
            let mut samples = [[0; 9]; 2];
            let repeats = if drain { 5_000 / n } else { 20_000 / n };
            for round in 0..9 {
                for side in 0..2 {
                    let iv = (side + round) % 2;
                    let t = Instant::now();
                    for _ in 0..repeats {
                        bb(bb(&batch).execute(iv == 1, busy, drain));
                    }
                    samples[iv][round] = t.elapsed().as_nanos() / repeats as u128;
                }
            }
            let [a, b] = samples.map(|mut v| {
                v.sort_unstable();
                v[4]
            });
            println!("{shape} n={n} busy={busy} drain={drain}  {a} -> {b}");
        }
    }
}
