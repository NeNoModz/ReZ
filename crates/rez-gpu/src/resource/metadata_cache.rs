//! Per-device immutable driver metadata. No resources, device references,
//! CPU/GPU addresses, data, or lifetime state are retained by these maps.
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::Mutex;

use windows::Win32::Graphics::Direct3D12::{
    D3D12_FEATURE_DATA_FORMAT_INFO, D3D12_FEATURE_FORMAT_INFO, D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    D3D12_RESOURCE_DESC, ID3D12Device,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;

const ALLOC_LIMIT: usize = 256;
const PLANE_LIMIT: usize = 256;
const FOOTPRINT_LIMIT: usize = 512;

/// Copy the exact named fields, not native padding, a normalized creation
/// description, or a subset that assumes some flags/sample counts don't
/// affect allocation and copy footprints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct DescKey {
    dimension: i32,
    alignment: u64,
    width: u64,
    height: u32,
    depth_or_array_size: u16,
    mip_levels: u16,
    format: i32,
    sample_count: u32,
    sample_quality: u32,
    layout: i32,
    flags: i32,
}

impl From<&D3D12_RESOURCE_DESC> for DescKey {
    fn from(d: &D3D12_RESOURCE_DESC) -> Self {
        Self {
            dimension: d.Dimension.0,
            alignment: d.Alignment,
            width: d.Width,
            height: d.Height,
            depth_or_array_size: d.DepthOrArraySize,
            mip_levels: d.MipLevels,
            format: d.Format.0,
            sample_count: d.SampleDesc.Count,
            sample_quality: d.SampleDesc.Quality,
            layout: d.Layout.0,
            flags: d.Flags.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct FootprintKey {
    desc: DescKey,
    subresource: u32,
    base_offset: u64,
}

pub(crate) type Footprint = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT, u32, u64, u64);

/// Owned by Host, so a different device has a different cache. The only
/// device for allocation and footprint methods is the Host's device.
#[derive(Default)]
pub(crate) struct MetadataCache {
    allocation: Mutex<HashMap<DescKey, u64>>,
    planes: Mutex<HashMap<i32, Option<u8>>>,
    footprints: Mutex<HashMap<FootprintKey, Footprint>>,
}

/// Misses perform the original query outside the mutex. Concurrent
/// misses may duplicate work, but no driver call participates in a new
/// lock order. A failed query is never installed (and still returns the
/// original failure value). Simple bounded generation clearing keeps
/// arbitrarily many distinct textures from growing retained metadata.
fn cached<K: Eq + Hash, V: Copy>(
    table: &Mutex<HashMap<K, V>>,
    key: K,
    limit: usize,
    query: impl FnOnce() -> V,
    valid: impl FnOnce(&V) -> bool,
) -> V {
    let hit = {
        let t = table.lock().unwrap_or_else(|e| e.into_inner());
        t.get(&key).copied()
    };
    if let Some(hit) = hit {
        return hit;
    }
    let result = query();
    if valid(&result) {
        let mut t = table.lock().unwrap_or_else(|e| e.into_inner());
        if !t.contains_key(&key) {
            if t.len() >= limit {
                t.clear();
            }
            t.insert(key, result);
        }
    }
    result
}

impl MetadataCache {
    /// GetResourceAllocationInfo(0, &[desc]).SizeInBytes, unchanged on a
    /// failed/sentinel result. Only callers on this Host's device use
    /// this cache; a resource's actual GetDesc still precedes this query.
    pub(crate) fn allocation_bytes(&self, device: &ID3D12Device, desc: &D3D12_RESOURCE_DESC) -> u64 {
        self.allocation_with(desc, crate::cpu_experiment::resource_metadata(), || {
            // SAFETY: a plain query on the live device, one descriptor.
            unsafe { device.GetResourceAllocationInfo(0, &[*desc]).SizeInBytes }
        })
    }

    fn allocation_with(&self, desc: &D3D12_RESOURCE_DESC, enabled: bool, query: impl FnOnce() -> u64) -> u64 {
        if !enabled {
            return query();
        }
        cached(&self.allocation, desc.into(), ALLOC_LIMIT, query, |&n| n != 0 && n != u64::MAX)
    }

    /// Called only after the resource's GetDevice identifies this Host's
    /// device. A failed format query (or a zero count) is not cached.
    pub(super) fn format_planes(&self, device: &ID3D12Device, format: DXGI_FORMAT) -> Option<u8> {
        self.planes_with(format, crate::cpu_experiment::resource_metadata(), || query_format_planes(device, format))
    }

    fn planes_with(&self, format: DXGI_FORMAT, enabled: bool, query: impl FnOnce() -> Option<u8>) -> Option<u8> {
        if !enabled {
            return query();
        }
        cached(&self.planes, format.0, PLANE_LIMIT, query, |&n| n.is_some_and(|v| v != 0))
    }

    /// Exact GetCopyableFootprints(desc, subresource, 1, base_offset)
    /// outputs. Keep the caller's original row-output initializations
    /// for the query path, and the old sentinel handling at the caller.
    /// The API defines these outputs anew for every successful call.
    pub(crate) fn copyable_footprint(
        &self,
        device: &ID3D12Device,
        desc: &D3D12_RESOURCE_DESC,
        subresource: u32,
        base_offset: u64,
        rows: u32,
        row_bytes: u64,
    ) -> Footprint {
        self.footprint_with(desc, subresource, base_offset, crate::cpu_experiment::resource_metadata(), || {
            let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
            let (mut rows, mut row_bytes, mut bytes) = (rows, row_bytes, 0u64);
            // SAFETY: outputs for exactly one subresource, as before.
            unsafe {
                device.GetCopyableFootprints(
                    desc, subresource, 1, base_offset,
                    Some(&mut footprint), Some(&mut rows), Some(&mut row_bytes), Some(&mut bytes),
                );
            }
            (footprint, rows, row_bytes, bytes)
        })
    }

    fn footprint_with(
        &self,
        desc: &D3D12_RESOURCE_DESC,
        subresource: u32,
        base_offset: u64,
        enabled: bool,
        query: impl FnOnce() -> Footprint,
    ) -> Footprint {
        if !enabled {
            return query();
        }
        let key = FootprintKey { desc: desc.into(), subresource, base_offset };
        cached(&self.footprints, key, FOOTPRINT_LIMIT, query, |(f, rows, row_bytes, bytes)| {
            *bytes != 0 && *bytes != u64::MAX && *rows != 0 && *row_bytes != 0
                && f.Footprint.Width != 0 && f.Footprint.Height != 0 && f.Footprint.Depth != 0
                && f.Footprint.RowPitch != 0
        })
    }
}

/// The original format query on the resource's own device, also used
/// without caching for a device that is not the global Host.
pub(super) fn query_format_planes(device: &ID3D12Device, format: DXGI_FORMAT) -> Option<u8> {
    let mut info = D3D12_FEATURE_DATA_FORMAT_INFO { Format: format, PlaneCount: 1 };
    // SAFETY: a plain query on a live device into the exact data structure.
    unsafe { device.CheckFeatureSupport(D3D12_FEATURE_FORMAT_INFO, (&raw mut info).cast(), size_of_val(&info) as u32) }
        .ok()
        .map(|_| info.PlaneCount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_DIMENSION_TEXTURE3D, D3D12_RESOURCE_FLAG_NONE,
        D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, D3D12_SUBRESOURCE_FOOTPRINT, D3D12_TEXTURE_LAYOUT_UNKNOWN,
        D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

    fn desc() -> D3D12_RESOURCE_DESC {
        D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 65536,
            Width: 1024,
            Height: 256,
            DepthOrArraySize: 2,
            MipLevels: 4,
            Format: DXGI_FORMAT(28),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_NONE,
        }
    }

    fn variants() -> Vec<D3D12_RESOURCE_DESC> {
        let d = desc();
        let mut different_count = d;
        different_count.SampleDesc.Count = 4;
        let mut different_quality = d;
        different_quality.SampleDesc.Quality = 1;
        vec![
            d,
            D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE3D, ..d },
            D3D12_RESOURCE_DESC { Alignment: 0, ..d },
            D3D12_RESOURCE_DESC { Width: 1025, ..d },
            D3D12_RESOURCE_DESC { Height: 255, ..d },
            D3D12_RESOURCE_DESC { DepthOrArraySize: 3, ..d },
            D3D12_RESOURCE_DESC { MipLevels: 0, ..d }, // not pre-normalized
            D3D12_RESOURCE_DESC { Format: DXGI_FORMAT(29), ..d },
            different_count,
            different_quality,
            D3D12_RESOURCE_DESC { Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ..d },
            D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, ..d },
        ]
    }

    fn fake_footprint(d: &D3D12_RESOURCE_DESC, sub: u32, base: u64) -> Footprint {
        let f = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
            Offset: base.next_multiple_of(512),
            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                Format: d.Format,
                Width: d.Width as u32,
                Height: d.Height,
                Depth: u32::from(d.DepthOrArraySize),
                RowPitch: 4096,
            },
        };
        (f, d.Height, 4 * d.Width, 65536 + u64::from(sub))
    }

    fn fields((f, rows, row_bytes, bytes): Footprint) -> (u64, i32, u32, u32, u32, u32, u32, u64, u64) {
        (f.Offset, f.Footprint.Format.0, f.Footprint.Width, f.Footprint.Height, f.Footprint.Depth,
            f.Footprint.RowPitch, rows, row_bytes, bytes)
    }

    #[test]
    fn resource_metadata_exact_descriptor_fields_and_per_host_cache() {
        let cache = MetadataCache::default();
        let other = MetadataCache::default();
        let descriptions = variants();
        for (i, d) in descriptions.iter().enumerate() {
            let n = 65536 * (i as u64 + 1);
            assert_eq!(cache.allocation_with(d, true, || n), n);
            assert_eq!(cache.allocation_with(d, true, || panic!("identical descriptor must hit")), n);
            // Even when fake outputs happen to be identical, distinct keys
            // must not share successful footprint metadata.
            let f = fake_footprint(d, 1, 512);
            assert_eq!(fields(cache.footprint_with(d, 1, 512, true, || f)), fields(f));
            assert_eq!(fields(cache.footprint_with(d, 1, 512, true, || panic!("identical key"))), fields(f));
        }
        assert_eq!(cache.allocation.lock().unwrap().len(), descriptions.len());
        assert_eq!(cache.footprints.lock().unwrap().len(), descriptions.len());
        assert_eq!(other.allocation_with(&descriptions[0], true, || 42), 42);
        assert_eq!(cache.allocation_with(&descriptions[0], true, || panic!("original host")), 65536);
        // Disabled path ignores even a populated cache.
        assert_eq!(cache.allocation_with(&descriptions[0], false, || 99), 99);
        assert_eq!(fields(cache.footprint_with(&descriptions[0], 1, 512, false, || fake_footprint(&descriptions[0], 9, 17))),
            fields(fake_footprint(&descriptions[0], 9, 17)));
    }

    #[test]
    fn resource_metadata_failures_retry_and_capacity_is_bounded() {
        let cache = MetadataCache::default();
        let d = desc();
        for bad in [u64::MAX, 0] {
            assert_eq!(cache.allocation_with(&d, true, || bad), bad);
        }
        assert!(cache.allocation.lock().unwrap().is_empty());
        assert_eq!(cache.allocation_with(&d, true, || 128), 128);
        assert_eq!(cache.allocation_with(&d, true, || panic!("success cached")), 128);

        let format = DXGI_FORMAT(45);
        for failure in [None, Some(0)] {
            assert_eq!(cache.planes_with(format, true, || failure), failure);
        }
        assert_eq!(cache.planes_with(format, true, || Some(2)), Some(2));
        assert_eq!(cache.planes_with(format, true, || panic!("success cached")), Some(2));
        assert_eq!(cache.planes_with(DXGI_FORMAT(46), true, || Some(1)), Some(1));
        assert_eq!(cache.planes_with(format, false, || None), None);

        let sub = 5;
        let base = 1234;
        let valid = fake_footprint(&d, sub, base);
        for bad in [u64::MAX, 0] {
            let mut result = valid;
            result.3 = bad;
            assert_eq!(fields(cache.footprint_with(&d, sub, base, true, || result)), fields(result));
        }
        let mut malformed = valid;
        malformed.1 = 0;
        assert_eq!(fields(cache.footprint_with(&d, sub, base, true, || malformed)), fields(malformed));
        assert!(cache.footprints.lock().unwrap().is_empty());
        assert_eq!(fields(cache.footprint_with(&d, sub, base, true, || valid)), fields(valid));
        assert_eq!(fields(cache.footprint_with(&d, sub, base, true, || panic!("success cached"))), fields(valid));

        for i in 0..(ALLOC_LIMIT + 2) {
            let variant = D3D12_RESOURCE_DESC { Width: i as u64 + 8192, ..d };
            cache.allocation_with(&variant, true, || 65536);
            assert!(cache.allocation.lock().unwrap().len() <= ALLOC_LIMIT);
        }
        for i in 0..(PLANE_LIMIT + 2) {
            cache.planes_with(DXGI_FORMAT(i as i32 + 1000), true, || Some(1));
            assert!(cache.planes.lock().unwrap().len() <= PLANE_LIMIT);
        }
        for i in 0..(FOOTPRINT_LIMIT + 2) {
            cache.footprint_with(&d, i as u32, 512, true, || valid);
            assert!(cache.footprints.lock().unwrap().len() <= FOOTPRINT_LIMIT);
        }
        // Capacity clearing removes old successes; misses still retry.
        assert_eq!(cache.allocation_with(&d, true, || 256), 256);
        assert_eq!(cache.planes_with(format, true, || Some(3)), Some(3));
        assert_eq!(fields(cache.footprint_with(&d, sub, base, true, || fake_footprint(&d, 9, 0))),
            fields(fake_footprint(&d, 9, 0)));
    }

    #[test]
    fn resource_metadata_exact_subresource_base_and_packed_plan_replay() {
        let cache = MetadataCache::default();
        let d = desc();
        let calls = std::cell::Cell::new(0);
        let run = |enabled| {
            let mut total = 0u64;
            let mut parts = Vec::new();
            // Exact plan order and alignment, including repeated subresource
            // numbers at different bases. Never infer sizes/offsets.
            for sub in [2, 1, 2, 3, 0, 1] {
                total = total.next_multiple_of(512);
                let f = cache.footprint_with(&d, sub, total, enabled, || {
                    calls.set(calls.get() + 1);
                    fake_footprint(&d, sub, total)
                });
                parts.push((sub, fields(f)));
                total += f.3;
            }
            (parts, total)
        };
        let original = run(false);
        assert_eq!(calls.get(), 6);
        assert_eq!(run(true), original);
        assert_eq!(calls.get(), 12);
        assert_eq!(run(true), original);
        assert_eq!(calls.get(), 12); // all six exact requests hit
        // A distinct base offset, including a nonaligned input that would
        // yield the same aligned result, must be a separate request.
        let a = fake_footprint(&d, 1, 1);
        let b = fake_footprint(&d, 1, 2);
        for (base, f) in [(1, a), (2, b)] {
            assert_eq!(fields(cache.footprint_with(&d, 1, base, true, || {
                calls.set(calls.get() + 1);
                f
            })), fields(f));
        }
        assert_eq!(calls.get(), 14);
    }

    #[test]
    fn resource_metadata_driver_query_runs_outside_cache_lock() {
        let cache = MetadataCache::default();
        let d = desc();
        let other = D3D12_RESOURCE_DESC { Width: 1, ..d };
        assert_eq!(cache.allocation_with(&d, true, || {
            // A reentrant numeric callback is not a driver but proves a
            // miss doesn't hold the cache mutex while querying.
            cache.allocation_with(&other, true, || 42) + 1
        }), 43);
        assert_eq!(cache.allocation_with(&other, true, || panic!("inner success")), 42);
    }
}
