//! WARP runs the actual legacy hash/compare/fetch and fused pipelines.
//! Group scheduling may permute tickets. Validate each permutation and
//! its byte ranges independently, including untouched slot padding.
use super::{Pass, make, pipeline, transition};
use super::super::{CARD_COMPARE_WIDE, CARD_FETCH, INFLIGHT_SLOT, card_compare_root_signature, card_fetch_root_signature};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

const PIECE: usize = 65536 / 4;
const SIZE: usize = 5 * PIECE;
const SLOT: usize = INFLIGHT_SLOT as usize / 4;
const SLOTS: usize = 4;
const OFFSET: usize = 3;
const CANARY: u32 = 0xabcdef23;
const WORDS: [usize; 5] = [32, 16, 16, SLOT * SLOTS, 1];

fn buffer(device: &ID3D12Device, kind: D3D12_HEAP_TYPE, words: usize) -> ID3D12Resource {
    let (flags, state) = match kind {
        D3D12_HEAP_TYPE_UPLOAD => (D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ),
        D3D12_HEAP_TYPE_READBACK => (D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST),
        _ => (D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON),
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: words as u64 * 4,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: flags,
        ..Default::default()
    };
    let mut result: Option<ID3D12Resource> = None;
    // SAFETY: live device, valid buffer and output.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut result).unwrap() };
    result.unwrap()
}

fn write(resource: &ID3D12Resource, data: &[u32]) {
    // SAFETY: upload sized below and idle at each write.
    unsafe {
        assert!(resource.GetDesc().Width >= data.len() as u64 * 4);
        let mut ptr = std::ptr::null_mut();
        resource.Map(0, None, Some(&mut ptr)).unwrap();
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast::<u32>(), data.len());
        resource.Unmap(0, None);
    }
}

fn check(device: &ID3D12Device, skew: usize, seed: u32, fused: bool) -> Vec<Vec<u32>> {
    let compare_root = card_compare_root_signature(device).unwrap();
    let compare = pipeline(device, &compare_root, CARD_COMPARE_WIDE).unwrap();
    let fetch_root = card_fetch_root_signature(device).unwrap();
    let fetch = pipeline(device, &fetch_root, CARD_FETCH).unwrap();
    let (root, pso) = make(device).unwrap();
    let [hashes, flags, table, slots, counter] = WORDS.map(|len| buffer(device, D3D12_HEAP_TYPE_DEFAULT, len));
    let seed_upload = buffer(device, D3D12_HEAP_TYPE_UPLOAD, 1);
    write(&seed_upload, &[seed]);
    let mut pass = Pass { root, pso, counter, zero: seed_upload, initialized: false };
    let gpu_counter = pass.counter.clone();
    let outputs = [&hashes, &flags, &table, &slots, &gpu_counter];
    let readback = buffer(device, D3D12_HEAP_TYPE_READBACK, WORDS.iter().sum());
    let source = buffer(device, D3D12_HEAP_TYPE_UPLOAD, SIZE);
    let init = buffer(device, D3D12_HEAP_TYPE_UPLOAD, SLOT * SLOTS + 1);
    let mut clear = vec![CANARY; SLOT * SLOTS + 1];
    clear[0] = if fused { CANARY } else { seed };
    write(&init, &clear);
    let mut data: Vec<u32> = (0..SIZE as u32).map(|n| n.wrapping_mul(0x9e3779b1) ^ (n >> 7)).collect();
    let count = (SIZE * 4 + skew).div_ceil(65536);
    let mut snapshots = Vec::new();
    let mut next = seed;
    let mut previous = vec![CANARY; SLOT * SLOTS];
    let mut prior_hashes = Vec::new();
    // SAFETY: the command resources and mapped buffers live past completion.
    // Each list completes before any CPU reads or changes its input.
    unsafe {
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
            Type: kind, ..Default::default()
        }).unwrap();
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        for frame in 0..5u64 {
            match frame {
                1 => data[2 * PIECE + 8] ^= 1,
                3 => data.iter_mut().for_each(|n| *n = !*n),
                _ => {}
            }
            write(&source, &data);
            let alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).unwrap();
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &alloc, Some(&compare)).unwrap();
            let uav = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
            let dst = D3D12_RESOURCE_STATE_COPY_DEST;
            let src = D3D12_RESOURCE_STATE_COPY_SOURCE;
            if frame == 0 {
                for i in 0..4 {
                    let from = if i == 2 { 0 } else { 4 };
                    list.CopyBufferRegion(outputs[i], 0, &init, from, 4 * WORDS[i] as u64);
                    list.ResourceBarrier(&[transition(outputs[i], dst, uav)]);
                }
            }
            let order = || {
                list.ResourceBarrier(&[D3D12_RESOURCE_BARRIER {
                    Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
                    Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
                    Anonymous: D3D12_RESOURCE_BARRIER_0 {
                        UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: std::mem::ManuallyDrop::new(None) }),
                    },
                }]);
            };
            let mut constants = [0u32, skew as u32, (SIZE * 4) as u32, count as u32, OFFSET as u32 * 4, 0, next, SLOTS as u32];
            let dispatch = |values: &[u32], resources: &[&ID3D12Resource]| {
                list.SetComputeRoot32BitConstants(0, values.len() as u32, values.as_ptr().cast(), 0);
                list.SetComputeRootShaderResourceView(1, source.GetGPUVirtualAddress());
                for (i, resource) in resources.iter().enumerate() {
                    list.SetComputeRootUnorderedAccessView(i as u32 + 2, resource.GetGPUVirtualAddress());
                }
                list.Dispatch(count as u32, 1, 1);
            };
            if frame == 0 {
                list.SetComputeRootSignature(&compare_root);
                list.SetPipelineState(&compare);
                dispatch(&constants[..6], &outputs[..2]);
                order();
            }
            constants[5] = 2;
            if fused {
                pass.bind(&list, &table, &slots);
                dispatch(&constants, &outputs[..2]);
            } else {
                list.SetComputeRootSignature(&compare_root);
                list.SetPipelineState(&compare);
                dispatch(&constants[..6], &outputs[..2]);
                order();
                list.SetComputeRootSignature(&fetch_root);
                list.SetPipelineState(&fetch);
                constants[5..].copy_from_slice(&[next, SLOTS as u32, count as u32]);
                dispatch(&constants, &outputs[1..4]);
            }
            let mut at = 0;
            for i in 0..if fused { 5 } else { 4 } {
                let bytes = 4 * WORDS[i] as u64;
                list.ResourceBarrier(&[transition(outputs[i], uav, src)]);
                list.CopyBufferRegion(&readback, at, outputs[i], 0, bytes);
                at += bytes;
            }
            list.Close().unwrap();
            queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>().unwrap())]);
            queue.Signal(&fence, frame + 1).unwrap();
            let start = std::time::Instant::now();
            while fence.GetCompletedValue() < frame + 1 {
                assert!(start.elapsed().as_secs() < 20, "compare/fetch timeout");
                std::thread::yield_now();
            }
            assert_eq!(fence.GetCompletedValue(), frame + 1, "device removed");
            let mut ptr = std::ptr::null_mut();
            readback.Map(0, None, Some(&mut ptr)).unwrap();
            let words = std::slice::from_raw_parts(ptr.cast::<u32>(), at as usize / 4).to_vec();
            readback.Unmap(0, None);
            let (metadata, rest) = words.split_at(WORDS[0] + WORDS[1]);
            let (entries, rest) = rest.split_at(WORDS[2]);
            let (slot_words, counter_word) = rest.split_at(WORDS[3]);
            let changed = &metadata[WORDS[0] + OFFSET..WORDS[0] + OFFSET + count];
            let mut ranks = Vec::new();
            for (i, &flag) in changed.iter().enumerate() {
                let lo = (i * 65536).saturating_sub(skew) / 16 * 4;
                let hi = ((i + 1) * 65536 - skew).min(4 * SIZE).div_ceil(16) * 4;
                let expected = frame == 3 || (frame == 1 && (lo..hi).contains(&(2 * PIECE + 8)));
                assert_eq!(flag, u32::from(expected));
                let k = entries[OFFSET + 1 + i];
                if !expected {
                    assert_eq!(k, u32::MAX);
                    continue;
                }
                let rank = k.wrapping_sub(next);
                ranks.push(rank);
                if k != u32::MAX && rank < SLOTS as u32 {
                    let off = k as usize % SLOTS * SLOT;
                    previous[off..off + hi - lo].copy_from_slice(&data[lo..hi]);
                }
            }
            ranks.sort_unstable();
            assert!(ranks.iter().copied().eq(0..ranks.len() as u32));
            next = next.wrapping_add(ranks.len() as u32);
            if fused {
                assert_eq!(entries[0], CANARY);
                assert_eq!(counter_word, &[next]);
            } else {
                assert_eq!(entries[0], next);
            }
            assert!(previous == slot_words, "slot data or padding mismatch: fused={fused} skew={skew} frame={frame}");
            assert!(entries[1..1 + OFFSET].iter().chain(&entries[1 + OFFSET + count..]).all(|&v| v == CANARY));
            if frame == 2 || frame == 4 {
                assert_eq!(&metadata[..WORDS[0]], prior_hashes.as_slice());
            }
            prior_hashes = metadata[..WORDS[0]].to_vec();
            snapshots.push(metadata.to_vec());
        }
    }
    snapshots
}

#[test]
fn card_fused_matches_on_warp() {
    // SAFETY: standalone WARP device. Missing WARP is a test failure.
    let device = unsafe {
        let factory: IDXGIFactory4 = CreateDXGIFactory1().unwrap();
        let adapter: IDXGIAdapter = factory.EnumWarpAdapter().unwrap();
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
        device.unwrap()
    };
    for (skew, seed) in [(0, 0), (1, u32::MAX - 2), (15, 3), (16, 0), (65535, u32::MAX)] {
        assert_eq!(check(&device, skew, seed, false), check(&device, skew, seed, true));
    }
    println!("CARD_FUSED_WARP_OK WARP matched 25 compare/fetch pairs (145 piece checks), 50 separate dispatches vs 25 fused, excluding initial hashes. Checked table[0] vs independent GPU counter, hashes, flags, ticket permutations and all slot bytes.");
}

#[path = "card_hash_runs_warp.rs"]
mod hash_runs;
