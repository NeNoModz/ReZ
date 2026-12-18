// Appended to the extracted production methods by bench_copy_spans.py.
use std::hint::black_box;
use std::time::Instant;

type Place = (usize, u64, u64);

fn check(batch: &[Place]) {
    let expected = baseline(batch.iter().copied());
    let actual = copy_spans(batch.iter().copied());
    assert_eq!(actual, expected, "batch {batch:?}");
}

fn measure(batch: &[Place], fast: bool, runs: usize) -> f64 {
    let start = Instant::now();
    for _ in 0..runs {
        let it = black_box(batch).iter().copied();
        black_box(if fast { copy_spans(it) } else { baseline(it) });
    }
    start.elapsed().as_secs_f64() * 1e9 / runs as f64
}

fn compare(name: &str, batch: Vec<Place>) {
    check(&batch);
    let mut sorted = batch.clone();
    sorted.sort_unstable();
    let mut skipped = 0;
    let mut groups = 0;
    for group in sorted.chunk_by(|a, b| a.0 == b.0) {
        groups += 1;
        if group.windows(2).all(|p| p[0].1 + p[0].2 <= p[1].1) {
            skipped += group.len();
        }
    }
    let runs = 200_000 / batch.len();
    let mut times = [[0.0; 11]; 2];
    for round in 0..12 {
        for i in 0..2 {
            let variant = (round + i) % 2;
            let ns = measure(&batch, variant == 1, runs);
            if round > 0 {
                times[variant][round - 1] = ns;
            }
        }
    }
    for row in &mut times {
        row.sort_by(f64::total_cmp);
    }
    println!("{name} uploads={} groups={groups} skipped_heap_pushes={skipped} baseline_ns={:.1} candidate_ns={:.1}",
             batch.len(), times[0][5], times[1][5]);
}

fn main() {
    let mut seed = 7u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for n in 0..20_000 {
        let len = next() % 100;
        let batch: Vec<Place> = (0..len)
            .map(|_| ((next() % (1 + n % 20)) as usize, next() % 128, next() % 24))
            .collect();
        check(&batch);
    }
    println!("20000 randomized batches matched in exact span order. Fallback planner only, median ns/batch.");
    for n in [8usize, 256, 4096] {
        compare("distinct", (0..n).rev().map(|i| (i, 0, 64)).collect());
        compare("reverse", (0..n as u64).rev().map(|i| (0, i * 64, 64)).collect());
        compare("overlap", (0..n as u64).map(|i| (0, i * 16, 64)).collect());
        compare("late_overlap", (0..n as u64).map(|i| (0, i * 64, if i + 2 == n as u64 { 65 } else { 64 })).collect());
    }
}
