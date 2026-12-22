//! Platform-independent barrier planning shared by the renderer and offline replay.

// D3D12_BARRIER_SYNC bits.
pub(crate) const SYNC_NONE: u32 = 0;
pub(crate) const SYNC_ALL: u32 = 0x1;
pub(crate) const SYNC_DRAW: u32 = 0x2;
pub(crate) const SYNC_INDEX_INPUT: u32 = 0x4;
pub(crate) const SYNC_VERTEX_SHADING: u32 = 0x8;
pub(crate) const SYNC_PIXEL_SHADING: u32 = 0x10;
pub(crate) const SYNC_DEPTH_STENCIL: u32 = 0x20;
pub(crate) const SYNC_RENDER_TARGET: u32 = 0x40;
pub(crate) const SYNC_SPLIT: u32 = 0x8000_0000;
pub(crate) const SYNC_COMPUTE_SHADING: u32 = 0x80;
pub(crate) const SYNC_COPY: u32 = 0x200;
pub(crate) const SYNC_EXECUTE_INDIRECT: u32 = 0x800;
pub(crate) const SYNC_ALL_SHADING: u32 = 0x1000;
// D3D12_BARRIER_ACCESS bits.
pub(crate) const ACCESS_COMMON: u32 = 0;
pub(crate) const ACCESS_UNORDERED_ACCESS: u32 = 0x10;
pub(crate) const ACCESS_DEPTH_STENCIL_WRITE: u32 = 0x20;
pub(crate) const ACCESS_SHADER_RESOURCE: u32 = 0x80;
pub(crate) const ACCESS_INDIRECT_ARGUMENT: u32 = 0x200;
pub(crate) const ACCESS_COPY_DEST: u32 = 0x400;
pub(crate) const ACCESS_COPY_SOURCE: u32 = 0x800;
pub(crate) const ACCESS_NO_ACCESS: u32 = 0x8000_0000;

/// The accesses each texture layout allows, for the layouts no other
/// contains (the specification's "Layout Access Compatibility", a direct
/// queue's): COMMON (SHADER_RESOURCE, COPY_DEST, COPY_SOURCE,
/// UNORDERED_ACCESS), GENERIC_READ (SHADER_RESOURCE, COPY_SOURCE,
/// DEPTH_STENCIL_READ, RESOLVE_SOURCE, SHADING_RATE_SOURCE), RENDER_TARGET,
/// DEPTH_STENCIL_WRITE (with DEPTH_STENCIL_READ), RESOLVE_DEST. The other
/// access bits are a buffer's, which has no layout.
pub(crate) const LAYOUTS: [u32; 5] = [0x80 | 0x400 | 0x800 | 0x10, 0x80 | 0x800 | 0x40 | 0x2000 | 0x10000, 0x8, 0x20 | 0x40, 0x1000];

/// Whether `D3D12_BARRIER_SUBRESOURCE_RANGE` `sub` covers flattened
/// `subresource` on a texture of `shape = [mips, slices, planes]`.
pub(crate) fn subresource_in_range(shape: [u32; 3], sub: [u32; 6], subresource: u32) -> bool {
    let [mips, slices, planes] = shape;
    let Some(total) = mips.checked_mul(slices).and_then(|n| n.checked_mul(planes)) else {
        return false;
    };
    if subresource >= total {
        return false;
    }
    if sub[1] == 0 {
        return sub[0] == u32::MAX || sub[0] == subresource;
    }
    box_contains(sub, subresource_coords(mips, slices, subresource))
}

fn subresource_coords(mips: u32, slices: u32, subresource: u32) -> [u32; 3] {
    [subresource % mips, (subresource / mips) % slices, subresource / (mips * slices)]
}

fn box_contains(sub: [u32; 6], [mip, slice, plane]: [u32; 3]) -> bool {
    mip >= sub[0]
        && mip < sub[0].saturating_add(sub[1])
        && slice >= sub[2]
        && slice < sub[2].saturating_add(sub[3])
        && plane >= sub[4]
        && plane < sub[4].saturating_add(sub[5])
}

/// Resolves the current host layout of flattened `subresource` starting from
/// `initial` and applying barrier `(sub, layout)` entries in recording order.
pub(crate) fn resolve_subresource_layout(
    shape: [u32; 3],
    initial: u32,
    entries: impl IntoIterator<Item = ([u32; 6], u32)>,
    subresource: u32,
) -> Option<u32> {
    let [mips, slices, planes] = shape;
    let total = mips.checked_mul(slices)?.checked_mul(planes)?;
    if subresource >= total {
        return None;
    }
    let mut layout = initial;
    for (sub, stated) in entries {
        if subresource_in_range(shape, sub, subresource) {
            layout = stated;
        }
    }
    Some(layout)
}

/// A global barrier: sync before and after, access before and after
/// (`D3D12_GLOBAL_BARRIER`'s layout).
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Global {
    pub(crate) sync: [u32; 2],
    pub(crate) access: [u32; 2],
}

/// What a group of an unknown type or an entry with a value outside the
/// title's mappings becomes: everything before, everything after.
pub(crate) const FULL: Global = Global { sync: [SYNC_ALL, SYNC_ALL], access: [ACCESS_COMMON, ACCESS_COMMON] };

impl Global {
    /// Whether D3D12 takes its access pair in a global barrier. A global
    /// barrier changes no texture's layout, so it "may not be used in
    /// transitions that otherwise would require a layout change"
    /// (Microsoft's D3D12EnhancedBarriers.md, "Global Barriers"; the debug
    /// layer's id 1331, and the list does not close): the accesses a
    /// texture can be given, before and after together, must be ones a
    /// single layout allows ([`LAYOUTS`]; that this is the runtime's test
    /// is read from its two refusals, DEPTH_STENCIL_WRITE to
    /// SHADER_RESOURCE and the rule for COMMON, not from the
    /// specification). Any access before (COMMON) goes with any after
    /// alone, and NO_ACCESS is no global barrier's.
    pub(crate) fn global_takes(&self) -> bool {
        let [before, after] = self.access;
        if before == ACCESS_COMMON || after == ACCESS_COMMON {
            return after == ACCESS_COMMON && before != ACCESS_NO_ACCESS;
        }
        if before == ACCESS_NO_ACCESS || after == ACCESS_NO_ACCESS {
            return false;
        }
        let textures = (before | after) & LAYOUTS.iter().fold(0, |all, l| all | l);
        LAYOUTS.iter().any(|layout| textures & !layout == 0)
    }
}

/// Whether an entry is one half of a split barrier (`SYNC_SPLIT` in either
/// sync slot). Split halves must keep identical access pairs and stay
/// paired (Microsoft's D3D12 Enhanced Barriers spec, "Split Barriers"), so
/// they are never merged, never used to cover another entry, and never
/// dropped by subsumption.
pub(crate) fn has_split(g: Global) -> bool {
    g.sync.iter().any(|&s| s & SYNC_SPLIT != 0)
}

/// Expands the aggregate sync scopes to the scopes they supersede
/// (Microsoft's D3D12 Enhanced Barriers spec, "Aggregate Synchronization
/// Scopes"): `DRAW` supersedes `INDEX_INPUT`, `VERTEX_SHADING`,
/// `PIXEL_SHADING`, `DEPTH_STENCIL` and `RENDER_TARGET`;
/// `ALL_SHADING` supersedes `VERTEX_SHADING`, `PIXEL_SHADING` and
/// `COMPUTE_SHADING`. Every other bit (including `SPLIT`) is kept as-is,
/// so an aggregate made only of its constituents does not claim the
/// aggregate bit itself: coverage stays conservative.
///
/// Ported code (the same-sync merge and subsumption pass): see NOTICE.md.
pub(crate) fn expand_sync(s: u32) -> u32 {
    let mut bits = s;
    if s & SYNC_DRAW != 0 {
        bits |= SYNC_INDEX_INPUT | SYNC_VERTEX_SHADING | SYNC_PIXEL_SHADING | SYNC_DEPTH_STENCIL | SYNC_RENDER_TARGET;
    }
    if s & SYNC_ALL_SHADING != 0 {
        bits |= SYNC_VERTEX_SHADING | SYNC_PIXEL_SHADING | SYNC_COMPUTE_SHADING;
    }
    bits
}

/// Whether sync scope `a` covers every stage of sync scope `b`, with
/// aggregate scopes expanded on both sides ([`expand_sync`]). `ALL`
/// covers everything.
pub(crate) fn sync_covers(a: u32, b: u32) -> bool {
    a & SYNC_ALL != 0 || expand_sync(a) & expand_sync(b) == expand_sync(b)
}

/// Whether access mask `a` covers access mask `b` on one side of a
/// barrier. `ACCESS_COMMON` is a wildcard: as `AccessBefore` it implies
/// the set of all write accesses, and as `AccessAfter` the data must be
/// available for any layout-compatible access (Microsoft's spec), so it
/// covers any specific access -- but never `NO_ACCESS`, which means no
/// access at all and is covered only by itself. Only `COMMON` covers
/// `COMMON`, whose zero value would pass every bitwise subset test.
pub(crate) fn access_covers(a: u32, b: u32) -> bool {
    a == b
        || (a == ACCESS_COMMON && b != ACCESS_NO_ACCESS)
        || (a != ACCESS_NO_ACCESS && b != ACCESS_NO_ACCESS && b != ACCESS_COMMON && a & b == b)
}

/// The union of two access masks for a merged barrier, or `None` when
/// either is `NO_ACCESS`: a `NO_ACCESS` side flushes and invalidates
/// nothing, so unioning it with a real access would invent work the
/// entry never asked for. `COMMON` absorbs any specific access.
pub(crate) fn merge_access(a: u32, b: u32) -> Option<u32> {
    if a == ACCESS_NO_ACCESS || b == ACCESS_NO_ACCESS {
        return None;
    }
    Some(if a == ACCESS_COMMON || b == ACCESS_COMMON { ACCESS_COMMON } else { a | b })
}

/// Alpha 2 global barrier planning with the merge and subsumption pass switched by
/// `merge_enabled` (the `REZ_BARRIER_MERGE` kill-switch). When it is
/// on, entries with identical sync masks first merge by unioning both
/// access slots -- only where neither side is `NO_ACCESS` and the
/// combined pair is still one D3D12 takes in a global barrier
/// ([`Global::global_takes`]) -- and an entry then drops when another
/// entry in the same call covers it on both sync and both access slots
/// ([`sync_covers`], [`access_covers`]). Split entries take no part in
/// either step. When it is off, only the exact-duplicate removal and
/// `FULL` collapse below run.
pub(crate) fn dedup_globals_with(kept: &mut Vec<Global>, merge_enabled: bool) {
    if merge_enabled && kept.len() > 1 {
        if kept.contains(&FULL) {
            // `FULL` covers every non-split entry; split halves keep
            // their pairing beside it.
            let splits: Vec<Global> = kept.iter().copied().filter(|&g| has_split(g)).collect();
            kept.clear();
            kept.push(FULL);
            kept.extend(splits);
            return;
        }
        // 1. Merge entries with identical sync masks when neither uses
        //    `NO_ACCESS` and the combined access pair still satisfies
        //    `Global::global_takes()`.
        let mut merged: Vec<Global> = Vec::with_capacity(kept.len());
        for &g in kept.iter() {
            if has_split(g) {
                merged.push(g);
                continue;
            }
            let mut combined = false;
            for prev in &mut merged {
                if has_split(*prev) {
                    continue;
                }
                if prev.sync == g.sync
                    && let (Some(a0), Some(a1)) =
                        (merge_access(prev.access[0], g.access[0]), merge_access(prev.access[1], g.access[1]))
                {
                    let candidate = Global { sync: prev.sync, access: [a0, a1] };
                    if candidate.global_takes() {
                        *prev = candidate;
                        combined = true;
                        break;
                    }
                }
            }
            if !combined {
                merged.push(g);
            }
        }
        // 2. Drop entries covered on both sync and both access slots by
        //    another entry in the same call (exact duplicates keep the
        //    first). Split entries are neither dropped nor coverers.
        kept.clear();
        for (i, &g) in merged.iter().enumerate() {
            let covered = !has_split(g)
                && merged.iter().enumerate().any(|(j, &other)| {
                    i != j
                        && !(g == other && i < j)
                        && !has_split(other)
                        && sync_covers(other.sync[0], g.sync[0])
                        && sync_covers(other.sync[1], g.sync[1])
                        && access_covers(other.access[0], g.access[0])
                        && access_covers(other.access[1], g.access[1])
                });
            if !covered {
                kept.push(g);
            }
        }
        return;
    }
    if kept.len() <= 1 {
        return;
    }
    if kept.contains(&FULL) {
        kept.clear();
        kept.push(FULL);
        return;
    }
    let mut write = 0;
    for read in 0..kept.len() {
        let g = kept[read];
        if !kept[..write].contains(&g) {
            kept[write] = g;
            write += 1;
        }
    }
    kept.truncate(write);
}

/// Compute each decision against the full merged set. Use compacted
/// prefixes as in Orbit, without interleaving merge and subsumption.
/// The order and split rules here are Alpha 2's. See NOTICE.md.
#[allow(dead_code)]
#[inline]
pub(crate) fn compact_globals(kept: &mut Vec<Global>, merge_enabled: bool) {
    if kept.len() < 2 {
        return;
    }
    if !merge_enabled {
        if kept.len() == 2 {
            if kept[1] == FULL {
                kept[0] = FULL;
            }
            if kept[0] == FULL || kept[0] == kept[1] {
                kept.truncate(1);
            }
        } else {
            dedup_globals_with(kept, false);
        }
        return;
    }
    if kept.contains(&FULL) {
        kept.retain(|&g| has_split(g));
        kept.insert(0, FULL);
        return;
    }
    if kept.len() > 64 {
        dedup_globals_with(kept, true);
        return;
    }
    compact_small(kept);
}

fn compact_small(kept: &mut Vec<Global>) {
    let mut used = 0;
    'input: for i in 0..kept.len() {
        let g = kept[i];
        if !has_split(g) {
            for prev in &mut kept[..used] {
                // Equal sync masks also imply the same split status.
                if prev.sync != g.sync {
                    continue;
                }
                let (Some(a), Some(b)) = (
                    merge_access(prev.access[0], g.access[0]),
                    merge_access(prev.access[1], g.access[1]),
                ) else {
                    continue;
                };
                let merged = Global {
                    sync: g.sync,
                    access: [a, b],
                };
                if merged.global_takes() {
                    *prev = merged;
                    continue 'input;
                }
            }
        }
        if used != i {
            kept[used] = g;
        }
        used += 1;
    }
    kept.truncate(used);
    if used < 2 {
        return;
    }
    let mut drop_mask = 0u64;
    for (j, &cover) in kept.iter().enumerate() {
        if has_split(cover) {
            continue;
        }
        // All aggregate bits expand to primitive scopes. Covering the
        // original mask therefore covers its entire expansion.
        let [a, b] = cover.sync.map(|v| {
            if v & SYNC_ALL != 0 {
                u32::MAX
            } else {
                expand_sync(v)
            }
        });
        for (i, &g) in kept.iter().enumerate() {
            if i == j || g.sync[0] & !a != 0 || g.sync[1] & !b != 0 || has_split(g) {
                continue;
            }
            if (j < i || g != cover)
                && access_covers(cover.access[0], g.access[0])
                && access_covers(cover.access[1], g.access[1])
            {
                drop_mask |= 1 << i;
            }
        }
    }
    if drop_mask != 0 {
        kept.retain(|_| {
            let keep = drop_mask & 1 == 0;
            drop_mask >>= 1;
            keep
        });
    }
}

/// The most recent covering transition overwrites every older value.
#[allow(dead_code)]
pub(crate) fn newest_layout(
    shape: [u32; 3],
    initial: u32,
    entries: impl DoubleEndedIterator<Item = ([u32; 6], u32)>,
    subresource: u32,
) -> Option<u32> {
    let total = shape[0].checked_mul(shape[1])?.checked_mul(shape[2])?;
    if subresource >= total {
        return None;
    }
    Some(
        entries
            .rev()
            .find_map(|(range, layout)| {
                subresource_in_range(shape, range, subresource).then_some(layout)
            })
            .unwrap_or(initial),
    )
}

#[allow(dead_code)]
pub(crate) fn newest_boxed_layout(
    shape: [u32; 3],
    initial: u32,
    entries: impl DoubleEndedIterator<Item = ([u32; 6], u32)>,
    subresource: u32,
) -> Option<u32> {
    let [mips, slices, planes] = shape;
    let total = mips.checked_mul(slices)?.checked_mul(planes)?;
    if subresource >= total {
        return None;
    }
    let mut entries = entries.rev();
    // The initial scan needs only flattened indices. Once it reaches a box,
    // use the same coordinates for all remaining boxes.
    for (range, layout) in entries.by_ref() {
        if range[1] != 0 {
            let coords = subresource_coords(mips, slices, subresource);
            if box_contains(range, coords) {
                return Some(layout);
            }
            return Some(
                entries
                    .find_map(|(range, layout)| {
                        let covered = if range[1] == 0 {
                            range[0] == u32::MAX || range[0] == subresource
                        } else {
                            box_contains(range, coords)
                        };
                        covered.then_some(layout)
                    })
                    .unwrap_or(initial),
            );
        }
        if range[0] == u32::MAX || range[0] == subresource {
            return Some(layout);
        }
    }
    Some(initial)
}
