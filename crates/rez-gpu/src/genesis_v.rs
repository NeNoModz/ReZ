//! Genesis V experiments. All switches are process-local and off by default.
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};
pub const COPY: u16 = 1;
pub const SHADOW: u16 = 2;
pub const CACHE: u16 = 4;
pub const RT: u16 = 8;

pub const COPY2: u16 = 16;
pub const RT2: u16 = 32;
const PROBE: u16 = 64;
const MATRIX: u16 = 128;
pub const COPY_TRACE: u16 = 256;
pub const RT_BUILD_STATS: u16 = 512;
const ALPHA1: u16 = COPY | SHADOW | CACHE | RT;
const NEW: u16 = COPY2 | RT2;

fn parse(value: &str) -> u16 {
    value.split(',').fold(0, |mask, item| {
        mask | match item.trim() {
            "copy" => COPY,
            "shadow" => SHADOW,
            "cache" => CACHE,
            "rt" => RT,
            "copy2" => COPY2,
            "rt2" => RT2,
            "alpha1" => ALPHA1,
            "new" => NEW,
            "probe" => PROBE,
            "matrix" => MATRIX,
            "hot" => PROBE | MATRIX,
            "copytrace" => COPY_TRACE,
            "rtstats" => RT_BUILD_STATS,
            "all" => ALPHA1 | NEW | PROBE | MATRIX,
            _ => 0,
        }
    })
}
pub fn enabled(bit: u16) -> bool {
    static MASK: OnceLock<u16> = OnceLock::new();
    *MASK.get_or_init(|| {
        let mask = parse(&std::env::var("REZ_GENESIS_V").unwrap_or_default());
        tracing::info!(
            "Genesis V alpha 3 requested copy={} shadow={} cache={} rt={} copy2={} rt2={} probe={} matrix={} copytrace={} rtstats={}",
            mask & COPY != 0,
            mask & SHADOW != 0,
            mask & CACHE != 0,
            mask & RT != 0,
            mask & COPY2 != 0,
            mask & RT2 != 0,
            mask & PROBE != 0,
            mask & MATRIX != 0,
            mask & COPY_TRACE != 0,
            mask & RT_BUILD_STATS != 0,
        );
        mask
    }) & bit
        != 0
}

// Taper only the retained cache over the final four percentage points.
// The ordinary trim still enforces recent holds, fence lifetimes and the hard guard.
pub fn ceiling(limit: u64, used: u64, budget: u64, floor: u64, enter: u64) -> u64 {
    if budget == 0 || limit <= floor || enter < 4 {
        return limit;
    }
    let budget = u128::from(budget);
    let remaining = (budget * u128::from(enter)).saturating_sub(u128::from(used) * 100);
    let span = 4 * budget;
    if remaining >= span {
        return limit;
    }
    let ratio = remaining * 65536 / span;
    floor + (u128::from(limit - floor) * ratio / 65536) as u64
}

static COUNTS: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];
pub const COVERED: usize = 0;
pub const COMPLETE: usize = 1;
pub const QUEUED: usize = 2;
pub const TAPER: usize = 3;
pub const RT_DECODE_REUSE: usize = 10;
pub fn note(index: usize) {
    if crate::cardzones::times() {
        COUNTS[index].fetch_add(1, Relaxed);
    }
}
pub fn build(top: bool, update: bool, repeat: bool) {
    if !crate::cardzones::times() {
        return;
    }
    note(if top { 4 } else { 5 });
    if update {
        note(6)
    }
    if repeat {
        note(7)
    }
}
pub fn dispatch(p: &crate::pipeline::host::HostPipeline, groups: Option<[u32; 3]>) {
    if !crate::cardzones::times() {
        return;
    }
    let Some(s) = p.stages.first() else { return };
    if s.shader.hash.as_str() != "39f0e9aeb156a61c" {
        return;
    }
    let index = if groups.is_some() { 8 } else { 9 };
    static LOGGED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    let count = LOGGED[index - 8].fetch_add(1, Relaxed);
    if count < 4 || count.is_power_of_two() {
        let t = s.translated();
        if count == 0 {
            tracing::info!(
                "Genesis V compute signature 39f0e9aeb156a61c stage={} replaced={} fallback={} resources={} root_cbvs={} root_srvs={} root_uavs={} memory={} structures={} walks={} heap_structures={} stores={} stores_images={} stores_by_address={} half_accesses={} lds_meetings={:?}",
                s.shader.stage,
                t.replaced,
                s.fallback,
                t.used.len(),
                s.root_cbvs.len(),
                s.root_srvs.len(),
                s.root_uavs.len(),
                s.plan.memory,
                s.plan.structures,
                s.walks_listed,
                s.heap_structures,
                t.stores,
                t.stores_images,
                t.stores_by_address,
                t.host.half_accesses,
                t.host.lds_meetings
            );
        }
        tracing::info!(
            "Genesis V 39f0e9aeb156a61c pipeline={} threads={:?} groups={groups:?} indirect={}",
            p.name,
            t.threads,
            groups.is_none()
        );
    }
    note(index);
}
pub fn frame() {
    static FRAMES: AtomicU64 = AtomicU64::new(0);
    if (FRAMES.fetch_add(1, Relaxed) + 1) % 150 != 0 {
        return;
    }
    crate::rt::report_build_stats();
    let [
        covered,
        complete,
        queued,
        taper,
        top,
        bottom,
        updates,
        repeats,
        direct,
        indirect,
        decoded_reuse,
    ] = COUNTS.each_ref().map(|c| c.swap(0, Relaxed));
    tracing::info!(
        "Genesis V 150 frames copy_fast={covered} copy_complete={complete} copy_waits={queued} taper_calls={taper} TLAS={top} BLAS={bottom} updates={updates} adjacent_same_destination={repeats} 39f0_direct={direct} 39f0_indirect={indirect} rt_decode_reuse={decoded_reuse}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switches() {
        assert_eq!(parse(""), 0);
        assert_eq!(parse("copy, cache,copy"), 5);
        assert_eq!(parse("alpha1"), 15);
        assert_eq!(parse("new"), parse("copy2,rt2"));
        assert_eq!(parse("new") & parse("alpha1"), 0);
        assert_eq!(parse("probe"), 64);
        assert_eq!(parse("matrix"), 128);
        assert_eq!(parse("hot"), parse("probe,matrix"));
        assert_eq!(parse("hot") & (ALPHA1 | NEW), 0);
        assert_eq!(parse("all"), 255);
        assert_eq!(parse("copytrace,rtstats"), COPY_TRACE | RT_BUILD_STATS);
        assert_eq!(parse("unknown"), 0);
    }
    #[test]
    fn pressure() {
        assert_eq!(ceiling(1024, 86, 100, 256, 90), 1024);
        assert_eq!(ceiling(1024, 88, 100, 256, 90), 640);
        assert_eq!(ceiling(1024, 90, 100, 256, 90), 256);
        assert_eq!(ceiling(128, 95, 100, 256, 90), 128);
        assert_eq!(ceiling(1024, 90, 0, 256, 90), 1024);
        let mut last = u64::MAX;
        for pct in 0..=100 {
            let cap = ceiling(u64::MAX, u64::MAX / 100 * pct, u64::MAX, 256, 90);
            assert!((256..=last).contains(&cap));
            last = cap;
        }
    }
}
