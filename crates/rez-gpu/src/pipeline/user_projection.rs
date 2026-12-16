//! An optional precompiled projection of a shader's immutable user-data
//! metadata. The values themselves (roots, table placement, descriptors,
//! host-generated words) are still read at each bind.
use rez_shader::{RootType, emit::UserData};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UserProjectionOp {
    /// Consecutive ordinary constant words from the same root parameter.
    Constants {
        slot: u8,
        dword: u32,
        index: u32,
        count: u32,
    },
    /// Everything else uses the original per-word binding path.
    Value(UserData),
}

fn enabled_setting(value: Option<&str>) -> bool {
    value == Some("1")
}

pub(crate) fn user_data_plan_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| enabled_setting(std::env::var("REZ_USER_DATA_PLAN").ok().as_deref()))
}

pub(super) fn compile(entries: &[UserData]) -> Vec<UserProjectionOp> {
    let mut ops = Vec::new();
    for &entry in entries {
        if entry.root != RootType::Constants {
            ops.push(UserProjectionOp::Value(entry));
            continue;
        }
        if let Some(UserProjectionOp::Constants { slot, dword, index, count }) = ops.last_mut() {
            if *slot == entry.slot
                && dword.checked_add(*count) == Some(entry.dword)
                && index.checked_add(*count) == Some(entry.index)
                && let Some(next) = count.checked_add(1)
            {
                *count = next;
                continue;
            }
        }
        ops.push(UserProjectionOp::Constants {
            slot: entry.slot,
            dword: entry.dword,
            index: entry.index,
            count: 1,
        });
    }
    ops
}

/// Copy the root's valid dwords and zero the part outside the root. A
/// missing/wrong root is represented by None. The caller is responsible
/// for any original diagnostic at that root and for bounding the output.
pub(crate) fn copy_constant_span(dst: &mut [u32], src: Option<&[u32]>, dword: u32) {
    let tail = src.and_then(|s| s.get(dword as usize..)).unwrap_or(&[]);
    let valid = dst.len().min(tail.len());
    dst[..valid].copy_from_slice(&tail[..valid]);
    dst[valid..].fill(0);
}

/// A table placement's first entry wins, matching the original .find().
/// None differs from a valid placement at offset zero.
#[cfg(test)]
fn first_table_offsets(made: &[(u8, u32)]) -> [Option<u32>; 256] {
    let mut offsets = [None; 256];
    for &(slot, offset) in made {
        offsets[usize::from(slot)].get_or_insert(offset);
    }
    offsets
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(index: u32, slot: u8, root: RootType, dword: u32) -> UserData {
        UserData { index, slot, root, dword }
    }

    #[test]
    fn only_explicit_one_enables_projection() {
        assert!(enabled_setting(Some("1")));
        for value in [None, Some(""), Some("0"), Some("true"), Some(" 1")] {
            assert!(!enabled_setting(value));
        }
    }

    #[test]
    fn coalesces_only_adjacent_same_root_constants_without_overflow() {
        use RootType::{Constants, Table};
        let entries = [
            entry(1, 2, Constants, 4),
            entry(2, 2, Constants, 5),
            entry(3, 2, Constants, 7), // discontiguous source
            entry(4, 3, Constants, 8), // different root
            entry(5, 3, Table, 9), // interleaved value
            entry(5, 3, Constants, 9), // same destination as previous
            entry(6, 3, Constants, 10),
            entry(7, 3, Constants, u32::MAX),
            entry(8, 3, Constants, 0), // not a wrapping run
            entry(u32::MAX, 3, Constants, 1),
            entry(0, 3, Constants, 2), // not a wrapping destination
        ];
        let ops = compile(&entries);
        assert_eq!(ops.len(), 9);
        assert_eq!(ops[0], UserProjectionOp::Constants { slot: 2, dword: 4, index: 1, count: 2 });
        assert_eq!(ops[3], UserProjectionOp::Value(entries[4]));
        assert_eq!(ops[4], UserProjectionOp::Constants { slot: 3, dword: 9, index: 5, count: 2 });
        assert_eq!(ops[5], UserProjectionOp::Constants { slot: 3, dword: u32::MAX, index: 7, count: 1 });
        assert_eq!(ops[6], UserProjectionOp::Constants { slot: 3, dword: 0, index: 8, count: 1 });
        assert_eq!(ops[7], UserProjectionOp::Constants { slot: 3, dword: 1, index: u32::MAX, count: 1 });
        assert_eq!(ops[8], UserProjectionOp::Constants { slot: 3, dword: 2, index: 0, count: 1 });
    }

    #[test]
    fn projection_matches_ordered_scalar_writes_including_missing_roots() {
        use RootType::{Constants, Other, Table};
        let roots: [Option<&[u32]>; 4] = [Some(&[10, 11, 12]), None, Some(&[]), None];
        // Slot 1 missing and slot 3 wrong type both give zeros for a
        // Constants request (the caller keeps its scalar diagnostic).
        let made = [(1u8, 0u32), (1, 98), (3, 45)];
        let entries = [
            entry(0, 0, Constants, 1),
            entry(1, 0, Constants, 2),
            entry(2, 0, Constants, 3), // partially out of range
            entry(3, 1, Constants, 0),
            entry(4, 1, Constants, 1),
            entry(5, 2, Constants, 0), // empty constants
            entry(6, 3, Constants, 0), // wrong root
            entry(0, 1, Table, 7),    // repeated dest, table zero must win
            entry(3, 0, Other(99), 7),
            entry(4, 3, Table, 0),
            entry(6, 0, Table, 0),   // no placement, original fallback
            entry(7, 0, Constants, u32::MAX),
            entry(8, 0, Constants, 0),
            entry(1, 0, Constants, 0), // repeated destination
        ];
        let mut scalar = [0u32; 10];
        let mut projected = [0u32; 10];
        let mut dynamic_calls = Vec::new();
        let scalar_value = |e: UserData| match e.root {
            Constants => roots[e.slot as usize].and_then(|r| r.get(e.dword as usize)).copied().unwrap_or(0),
            Table => made.iter().find(|(slot, _)| *slot == e.slot).map(|(_, offset)| *offset).unwrap_or(0x1234),
            Other(_) => 77,
            _ => 0,
        };
        for &e in &entries {
            scalar[e.index as usize] = scalar_value(e);
        }
        let offsets = first_table_offsets(&made);
        assert_eq!(offsets[1], Some(0));
        assert_eq!(offsets[0], None);
        for op in compile(&entries) {
            match op {
                UserProjectionOp::Constants { slot, dword, index, count } => {
                    copy_constant_span(&mut projected[index as usize..(index + count) as usize], roots[slot as usize], dword);
                }
                UserProjectionOp::Value(e) => {
                    dynamic_calls.push(e);
                    projected[e.index as usize] = if e.root == Table {
                        offsets[e.slot as usize].unwrap_or_else(|| scalar_value(e))
                    } else {
                        scalar_value(e)
                    };
                }
            }
        }
        assert_eq!(projected, scalar);
        assert_eq!(dynamic_calls, entries.iter().copied().filter(|e| e.root != Constants).collect::<Vec<_>>());
        assert_eq!(projected, [0, 10, 0, 77, 45, 0, 0x1234, 0, 10, 0]);
    }
}
