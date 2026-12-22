// rustc --edition 2024 -O tools/rt_instance_bench.rs -o rt_instance_bench.exe
// CPU timing is only for the incremental pack step (including allocation and
// teardown). Read counts model each shader's control flow, not cache traffic,
// hardware instruction counts, or the cost of a wave on a specific GPU.
#[path = "../crates/rez-gpu/src/rt/instance_lookup.rs"]
mod instance_lookup;

use std::hint::black_box;
use std::time::Instant;

fn baseline(table: &[u64], offsets: &[u32], key: u64) -> (Option<(u64, u32)>, usize) {
    let (mut low, mut high, mut loads) = (0, offsets.len(), 0);
    while low < high {
        loads += 1;
        let mid = (low + high) / 2;
        if table[2 * mid] < key {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    if low < offsets.len() {
        loads += 1;
        if table[2 * low] == key {
            return (Some((table[2 * low + 1], offsets[low])), loads + 1);
        }
    }
    (None, loads)
}

fn compare(n: usize, mixed: bool) {
    let mut table = Vec::with_capacity(n * 2);
    let mut offsets = Vec::with_capacity(n);
    for i in 1..=n as u64 {
        let key = if mixed { i * 0x1_0000_0100 } else { 0x1234_0000_0000 + i * 65536 };
        table.extend([key, 0x3456_7000_0000_0000 + i * 0x1000]);
        offsets.push(if i % 7 == 0 { u32::MAX } else { (i * 16) as u32 });
    }
    let packed = instance_lookup::pack(&table, &offsets).expect("fixture unexpectedly fell back");
    assert_eq!(table.len(), packed.table.len());
    assert_eq!(offsets.len(), packed.directory.len());
    let split = instance_lookup::pack_with(&table, &offsets, true).unwrap();
    let mut load_counts = [0usize; 3];
    let mut wave_counts = [0usize; 3];
    let mut state = 0x5b71_7318_1242_9432u64;
    // Each synthetic 32-lane group includes two misses and 30 hits.
    let waves = 8192usize;
    for _ in 0..waves {
        let mut maximum = [0usize; 3];
        for lane in 0..32 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let key = table[2 * (state as usize % n)] + u64::from(lane < 2);
            let (reference, old) = baseline(&table, &offsets, key);
            let (candidate, new) = instance_lookup::probe(&packed, key);
            assert_eq!(reference, candidate, "n={n} key={key:#x}");
            let (actual, split_loads) = instance_lookup::probe(&split, key);
            assert_eq!(reference, actual);
            assert!(split_loads <= new);
            for (i, loads) in [old, new, split_loads].into_iter().enumerate() {
                load_counts[i] += loads;
                maximum[i] = maximum[i].max(loads);
            }
        }
        for i in 0..3 {
            wave_counts[i] += maximum[i];
        }
    }
    let mut samples = [0.0; 11];
    let repeats = 262144 / n;
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..repeats {
            let (uploaded, control) = instance_lookup::upload_with(true, true, black_box(&table), black_box(&offsets), |words, dirs| {
                black_box((words, dirs));
                Some(())
            });
            assert!(uploaded.is_some() && control != 0);
        }
        *sample = start.elapsed().as_secs_f64() * 1e6 / repeats as f64;
    }
    samples.sort_by(f64::total_cmp);
    let mean = load_counts.map(|c| c as f64 / (waves * 32) as f64);
    let peak = wave_counts.map(|c| c as f64 / waves as f64);
    println!(
        "shape={} entries={n} bytes={} queries={} mean_loads={:.2}->{:.2}->{:.2} mean_max_over_32={:.2}->{:.2}->{:.2} pack_median_us={:.2}",
        if mixed { "mixed64" } else { "stride64k" }, n * 20, waves * 32, mean[0], mean[1], mean[2], peak[0], peak[1], peak[2], samples[5]
    );
}

fn main() {
    println!("Synthetic exact lookup comparison. Modeled loads: sorted, packed, split. CPU pack time is additional per rebuilt snapshot.");
    for n in [64, 1024, 1536, 4095, 16384, 65536] {
        for mixed in [false, true] {
            compare(n, mixed);
        }
    }
}
