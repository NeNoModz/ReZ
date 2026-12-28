//! Optional GPU lookup for the immutable BLAS table. Costs exactly the two
//! original array sizes on the GPU. The input stays sorted for CPU diagnostics,
//! fallback, and the per-list scratch upload if the slab cannot be allocated.
//!
//! t1: full 64-bit name, host bits 8..40, host bits 40..44 | copy bits 4..32.
//! t2: bucket start in bits 0..24, count in bits 24..32.
//! Root word 3: host bits 44..64 in bits 12..32, bucket log2 in bits 0..5 and split flag in bit 5.
//! Zero selects the original encoding. Copies are 16-byte aligned, except
//! NONE (all ones). Reject *any* value that cannot round-trip, including
//! the aligned offset that would collide with NONE. See INSTANCES in rt.rs.

pub struct Packed {
    pub table: Vec<u64>,
    pub directory: Vec<u32>,
    pub control: u32,
}

// Bit 5 marks a directory which also uses the fractional power-of-two tail.
// A bucket is only split, so no chain can grow relative to the old encoding.
const SPLIT: u32 = 32;

fn slot(hash: u32, bits: u32, n: usize, split: bool) -> usize {
    let base = 1usize << bits;
    let candidate = hash as usize & (base * 2 - 1);
    if split && candidate < n { candidate } else { candidate & (base - 1) }
}

const MAX_CHAIN: u32 = 15;
const TOP: u64 = 0xffff_f000_0000_0000;

#[inline]
fn hash(key: u64) -> u32 {
    let mut x = key as u32 ^ ((key >> 32) as u32).wrapping_mul(0x9e37_79b9);
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 16;
    x = x.wrapping_mul(0xc2b2_ae35);
    x ^ (x >> 16)
}

fn zeroed<T: Default + Clone>(n: usize) -> Option<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).ok()?;
    v.resize(n, T::default());
    Some(v)
}

/// The producer iterates a BTreeMap, so keys are unique. Stable scatter
/// also preserves lower_bound's first match for duplicate test inputs.
pub fn pack(table: &[u64], offsets: &[u32]) -> Option<Packed> {
    pack_with(table, offsets, false)
}

pub fn pack_with(table: &[u64], offsets: &[u32], split: bool) -> Option<Packed> {
    let n = offsets.len();
    if !(64..=0xff_ffff).contains(&n) || table.len() != 2 * n {
        return None;
    }
    let top = table[1] & TOP;
    let bits = n.ilog2();
    let split = split && !n.is_power_of_two();
    let buckets = if split { n } else { 1usize << bits };
    let bucket = |k| slot(hash(k), bits, n, split);
    let mut directory = zeroed::<u32>(n)?;
    let mut slot_ids = zeroed::<u32>(n)?;
    for ((pair, &offset), slot_id) in table.chunks_exact(2).zip(offsets).zip(slot_ids.iter_mut()) {
        if pair[1] & (TOP | 255) != top || (offset != u32::MAX && (offset & 15 != 0 || offset == 0xffff_fff0)) {
            return None;
        }
        let b = bucket(pair[0]);
        *slot_id = b as u32;
        let count = &mut directory[b];
        *count += 1;
        if *count > MAX_CHAIN {
            return None;
        }
    }
    let mut end = 0;
    for d in &mut directory[..buckets] {
        end += *d;
        *d = end | (*d << 24);
    }
    let mut packed = zeroed::<u64>(2 * n)?;
    for ((pair, &offset), &slot_id) in table.chunks_exact(2).zip(offsets).zip(&slot_ids).rev() {
        let d = &mut directory[slot_id as usize];
        *d -= 1;
        let at = (*d & 0xff_ffff) as usize * 2;
        packed[at] = pair[0];
        packed[at + 1] = ((pair[1] >> 8) & 0xf_ffff_ffff) | (u64::from(offset & !15) << 32);
    }
    Some(Packed { table: packed, directory, control: (top >> 32) as u32 | bits | if split { SPLIT } else { 0 } })
}

/// Upload exactly once. A failed upload keeps the original CPU slices alive
/// for per-list scratch, which is always read in sorted mode (control zero).
pub fn upload<T>(
    enabled: bool,
    table: &[u64],
    offsets: &[u32],
    send: impl FnOnce(&[u64], &[u32]) -> Option<T>,
) -> (Option<T>, u32) {
    upload_with(enabled, false, table, offsets, send)
}

pub fn upload_with<T>(
    enabled: bool,
    split: bool,
    table: &[u64],
    offsets: &[u32],
    send: impl FnOnce(&[u64], &[u32]) -> Option<T>,
) -> (Option<T>, u32) {
    if enabled && let Some(p) = pack_with(table, offsets, split) {
        return match send(&p.table, &p.directory) {
            Some(gpu) => (Some(gpu), p.control),
            None => (None, 0),
        };
    }
    (send(table, offsets), 0)
}

/// CPU model of the shader's exact integer operations, including its memory
/// accesses. Only used by differential tests and the standalone benchmark.
#[allow(dead_code)]
pub fn probe(p: &Packed, key: u64) -> (Option<(u64, u32)>, usize) {
    let d = p.directory[slot(hash(key), p.control & 31, p.directory.len(), p.control & SPLIT != 0)];
    let start = (d & 0xff_ffff) as usize;
    let count = (d >> 24) as usize;
    for j in 0..count {
        let at = 2 * (start + j);
        if p.table[at] == key {
            let z = p.table[at + 1] as u32;
            let w = (p.table[at + 1] >> 32) as u32;
            let lo = z << 8;
            let hi = (p.control & 0xffff_f000) | ((w & 15) << 8) | (z >> 24);
            let offset = w & !15;
            let copy = if offset == 0xffff_fff0 { u32::MAX } else { offset };
            return (Some(((u64::from(hi) << 32) | u64::from(lo), copy)), 2 + j);
        }
    }
    (None, 1 + count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_directory_preserves_duplicates_and_fallbacks() {
        for n in [64, 65, 95, 127, 128, 129, 4095] {
            let table: Vec<u64> = (0..n).flat_map(|i| [i as u64 / 2, (i as u64 + 1) << 8]).collect();
            let offsets: Vec<u32> = (0..n).map(|i| i as u32 * 16).collect();
            let original = pack(&table, &offsets).unwrap();
            let split = pack_with(&table, &offsets, true).unwrap();
            assert_eq!(split.directory.len(), n);
            assert_eq!(split.control & SPLIT != 0, !n.is_power_of_two());
            for key in 0..n as u64 {
                let (old, reads) = probe(&original, key);
                let (new, cost) = probe(&split, key);
                assert_eq!(old, new);
                assert!(cost <= reads);
            }
            assert_eq!(upload_with(true, true, &table, &offsets, |_, _| None::<()>), (None, 0));
            let mut invalid = offsets;
            invalid[0] = 3;
            let (uploaded, control) = upload_with(true, true, &table, &invalid, |t, o| Some(t == table && o == invalid));
            assert_eq!((uploaded, control), (Some(true), 0));
        }
    }

    #[test]
    fn failed_packed_upload_keeps_sorted_scratch_and_zero_control() {
        let mut table: Vec<u64> = (0..64u64).flat_map(|i| [i, i << 8]).collect();
        let offsets = [0u32; 64];
        let p = pack(&table, &offsets).unwrap();
        assert_ne!(p.control, 0);
        for outcome in [Some(12), None] {
            let result = upload(true, &table, &offsets, |words, directory| {
                assert_eq!(words, p.table.as_slice());
                assert_eq!(directory, p.directory.as_slice());
                outcome
            });
            assert_eq!(result, (outcome, if outcome.is_some() { p.control } else { 0 }));
        }
        assert_eq!(table, (0..64u64).flat_map(|i| [i, i << 8]).collect::<Vec<_>>());
        for enabled in [false, true] {
            if enabled {
                table[1] = 1; // unsupported alignment, sorted slab
            }
            let result = upload(enabled, &table, &offsets, |words, copies| {
                assert_eq!(words, table.as_slice());
                assert_eq!(copies, offsets.as_slice());
                Some(21)
            });
            assert_eq!(result, (Some(21), 0));
        }
    }

    #[test]
    fn rejects_unrepresentable_inputs_and_long_chains() {
        let table: Vec<u64> = (0..64u64).flat_map(|i| [i, i << 8]).collect();
        let offsets = [0u32; 64];
        assert!(pack(&table, &offsets).is_some());
        assert!(pack(&[], &[]).is_none());
        assert!(pack(&table[..126], &offsets[..63]).is_none());
        assert!(pack(&table[..127], &offsets).is_none());
        for bad in [1, 255, 1 << 44, u64::MAX] {
            let mut t = table.clone();
            t[3] = bad;
            assert!(pack(&t, &offsets).is_none());
        }
        for bad in [1, 15, 0xffff_fff0] {
            let mut o = offsets;
            o[0] = bad;
            assert!(pack(&table, &o).is_none());
        }
        let colliding: Vec<u64> = (0..).filter(|&k| hash(k) & 63 == 0).take(64).flat_map(|k| [k, 0]).collect();
        assert!(pack(&colliding, &offsets).is_none());
    }

    #[test]
    fn packed_lookup_matches_first_exact_key_in_sorted_table() {
        let mut seed = 0xa111_e135_90fc_0123u64;
        let mut random = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for n in [64, 65, 127, 128, 511, 1000, 8192, 65_537] {
            let mut keys: Vec<u64> = (5..n).map(|_| random()).collect();
            keys.extend([0, u64::MAX, 1, 1, (1 << 32) + 1]);
            keys.sort_unstable();
            let table: Vec<_> = keys.iter().enumerate().flat_map(|(i, &key)| {
                let gpu = if i == 0 { TOP } else if i == 1 { !255 } else { (random() & !255) | TOP };
                [key, gpu]
            }).collect();
            let offsets: Vec<_> = (0..n).map(|i| match i {
                0 => 0,
                1 => 0xffff_ffe0,
                2 => u32::MAX,
                _ => random() as u32 & 0x7fff_fff0,
            }).collect();
            let p = pack(&table, &offsets).unwrap();
            assert_eq!((p.table.len(), p.directory.len()), (table.len(), offsets.len()));
            for key in keys.iter().copied().chain((0..n).map(|_| random())) {
                let idx = keys.partition_point(|&k| k < key);
                let expected = (keys.get(idx) == Some(&key)).then(|| (table[2 * idx + 1], offsets[idx]));
                let (result, reads) = probe(&p, key);
                assert_eq!(result, expected);
                assert!(reads <= MAX_CHAIN as usize + 1);
            }
        }
    }
}
