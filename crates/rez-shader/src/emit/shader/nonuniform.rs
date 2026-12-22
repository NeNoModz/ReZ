//! Adapted from ka1qux/clancy-bogdy d2050385 (CLANCY_HEAP_NONUNIFORM).
//! RDNA 2 lighting and flag preservation adapted from VODKA RDNA PR #336
//! (GPL-3.0), which credits MrEikka/jaxe v2026.12.18.6 and .7.
//! The workaround is program-specific. Forcing every dynamic index can
//! crash the driver on other generations of Radeon hardware.

use super::super::{bitcode::V, by_hash, lower};
use std::sync::OnceLock;

const DECALS: u64 = 0x3e28_ebd6_128b_d351;
const INDIRECT_LIGHTING: u64 = 0x3e7c_51f5_a390_d0f0;
const RDNA2_PROGRAMS: [u64; 2] = [DECALS, INDIRECT_LIGHTING];

struct Policy {
    include_default: bool,
    force_decals: bool,
    hashes: Vec<u64>,
}

impl Policy {
    fn parse(value: &str) -> Self {
        let value = value.trim().to_ascii_lowercase();
        let mut hashes = Vec::new();
        let mut include_default = false;
        let mut force_decals = false;
        match value.as_str() {
            "off" | "0" | "none" | "false" | "no" => {}
            "on" | "1" | "true" | "yes" => {
                // Preserve the historical decal override on other devices.
                force_decals = true;
                include_default = true;
            }
            list => {
                for item in list.split(',').map(str::trim) {
                    if item == "default" {
                        include_default = true;
                    } else {
                        let digits = item.strip_prefix("0x").unwrap_or(item);
                        if digits.len() == 16
                            && digits.bytes().all(|b| b.is_ascii_hexdigit())
                            && let Ok(hash) = u64::from_str_radix(digits, 16)
                        {
                            hashes.push(hash);
                        }
                    }
                }
                // An empty or misspelled override keeps the host's conservative default.
                include_default |= hashes.is_empty();
            }
        }
        Self {
            include_default,
            force_decals,
            hashes,
        }
    }

    fn applies(&self, hash: u64, amd: bool, rdna2: bool) -> bool {
        hash != 0
            && ((self.include_default && amd && rdna2 && RDNA2_PROGRAMS.contains(&hash))
                || (self.force_decals && hash == DECALS)
                || self.hashes.contains(&hash))
    }

    fn preserve_marks(&self, hash: u64, amd: bool, rdna2: bool) -> bool {
        amd && rdna2 && RDNA2_PROGRAMS.contains(&hash) && self.applies(hash, amd, rdna2)
    }
}

fn policy() -> &'static Policy {
    static POLICY: OnceLock<Policy> = OnceLock::new();
    POLICY.get_or_init(|| Policy::parse(&std::env::var("REZ_HEAP_NONUNIFORM").unwrap_or_default()))
}

/// Keep the workaround's marks through uniformity cleanup for these RDNA 2 shaders.
pub(super) fn preserve_marks() -> bool {
    policy().preserve_marks(
        by_hash::current_hash(),
        lower::host_is_amd(),
        lower::host_is_rdna2(),
    )
}

pub(super) fn for_index(index: V, per_lane: bool) -> bool {
    if per_lane || matches!(index, V::Const(_)) {
        return per_lane;
    }
    policy().applies(
        by_hash::current_hash(),
        lower::host_is_amd(),
        lower::host_is_rdna2(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTHER: u64 = 0x1234_5678_90ab_cdef;

    #[test]
    fn constant_indices_and_explicit_lane_flags_are_preserved() {
        let _guard = by_hash::enter_hash(DECALS);
        assert!(!for_index(V::Const(0), false));
        assert!(for_index(V::Const(0), true));
        assert!(for_index(V::Inst(0), true));
    }

    #[test]
    fn defaults_only_apply_to_the_two_rdna2_programs() {
        for value in ["", " Default ", "all", "3e28ebd6", "invalid"] {
            let policy = Policy::parse(value);
            for hash in RDNA2_PROGRAMS {
                assert!(policy.applies(hash, true, true));
                assert!(policy.preserve_marks(hash, true, true));
                assert!(!policy.applies(hash, true, false));
                assert!(!policy.applies(hash, false, true));
            }
            assert!(!policy.applies(OTHER, true, true));
        }
    }

    #[test]
    fn explicit_programs_replace_or_extend_the_default() {
        let off = Policy::parse("OFF");
        for hash in RDNA2_PROGRAMS {
            assert!(!off.applies(hash, true, true));
            assert!(!off.preserve_marks(hash, true, true));
        }
        let forced = Policy::parse("1");
        assert!(forced.applies(DECALS, false, false));
        assert!(!forced.preserve_marks(DECALS, true, false));
        assert!(forced.applies(INDIRECT_LIGHTING, true, true));
        assert!(!forced.applies(INDIRECT_LIGHTING, true, false));
        assert!(!forced.applies(OTHER, true, true));
        let one = Policy::parse("0X3E7C51F5A390D0F0, garbage");
        assert!(one.applies(INDIRECT_LIGHTING, false, false));
        assert!(!one.preserve_marks(INDIRECT_LIGHTING, false, false));
        assert!(one.preserve_marks(INDIRECT_LIGHTING, true, true));
        assert!(!one.applies(DECALS, true, true));
        let both = Policy::parse("default, 1234567890abcdef, 0000000000000000");
        assert!(both.applies(DECALS, true, true));
        assert!(!both.applies(DECALS, false, false));
        assert!(both.applies(OTHER, true, false));
        assert!(!both.preserve_marks(OTHER, true, true));
        assert!(!both.applies(0, true, true));
    }
}
