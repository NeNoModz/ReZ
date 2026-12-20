//! Standalone scheduler microbenchmark. Both algorithms are forced for
//! comparison, even when the engine would choose the original path.
#[allow(dead_code)]
#[path = "../crates/rez-gpu/src/genesis/iii.rs"]
mod g3;
use std::{collections::VecDeque, hint::black_box as bb, sync::Arc, time::Instant};
fn main() {
    for order in ["fifo", "reverse", "shuffle"] {
        for n in [16, 32, 64, 128, 256, 512, 1024, 2048] {
            let jobs = (0..n).map(Arc::new).collect::<Vec<_>>();
            let mut pending = jobs.clone();
            let mut seed = 13u64;
            for i in 1..n {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                if order == "shuffle" {
                    pending.swap(i, (seed >> 32) as usize % (i + 1));
                }
            }
            if order == "reverse" {
                pending.reverse();
            }
            let queue = jobs.iter().cloned().collect::<VecDeque<_>>();
            let indexed = g3::index_queue(&queue, &pending, Arc::ptr_eq);
            let mut check = queue;
            assert_eq!(
                g3::promote(&mut check, &pending, |v| Arc::as_ptr(v) as usize, |_| false),
                pending
            );
            assert!(check.is_empty());
            let mut samples = [vec![], vec![]];
            for r in 0..7 {
                for side in 0..2 {
                    let fast = (r + side) % 2;
                    let repeats = 30000 / n;
                    let t = Instant::now();
                    for _ in 0..repeats {
                        let mut queue: VecDeque<_> = bb(&jobs).iter().cloned().collect();
                        let out = if fast == 1 {
                            g3::promote(
                                &mut queue,
                                bb(&pending),
                                |v| Arc::as_ptr(v) as usize,
                                |_| false,
                            )
                        } else {
                            let mut out = Vec::with_capacity(n);
                            for r in bb(&pending) {
                                if let Some(i) = queue.iter().position(|v| Arc::ptr_eq(v, r)) {
                                    out.push(queue.remove(i).unwrap());
                                }
                            }
                            out
                        };
                        assert_eq!(bb(out.len()), n);
                        bb(out);
                    }
                    samples[fast].push(t.elapsed().as_nanos() / repeats as u128);
                }
            }
            for s in &mut samples {
                s.sort_unstable()
            }
            println!(
                "{order} n={n} index={indexed}: {} -> {}ns",
                samples[0][3], samples[1][3]
            );
        }
    }
}
