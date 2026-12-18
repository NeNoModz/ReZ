//! Exercise the original and grouped mode-zero command streams against
//! identical post-upload data, then run the real synchronous compare.
use super::*;
use crate::host::card_hash_runs::{Span, record};

const P: u32 = 65_536;
const BYTES: u32 = SIZE as u32 * 4;
const HASH_WORDS: usize = 32;
const FLAG_WORDS: usize = 20;
const EDITS_AT: usize = 11;

fn run(
    device: &ID3D12Device,
    root: &ID3D12RootSignature,
    pso: &ID3D12PipelineState,
    skew: u32,
    grouped: bool,
) -> (Vec<u32>, u64) {
    let count = (BYTES + skew).div_ceil(P);
    let edge = 2 * P - skew;
    // The third range straddles an edge. Piece 3 must stay untouched.
    let ranges = [
        (0, 1),
        (edge - 96, edge - 64),
        (edge - 7, edge + 1),
        (edge + 7, edge + 10),
        (edge + 2 * P + 81, edge + 2 * P + 84),
        (BYTES - 1, BYTES),
    ];
    let spans = ranges.map(|(a, b)| {
        let first = (skew + a) / P;
        Span { first, skew, pieces: (skew + b).div_ceil(P) - first }
    });
    let edits = [0, (edge + 817) / 4, BYTES / 4 - 1];
    let mut data: Vec<u32> = (0..SIZE as u32).map(|i| i.wrapping_mul(0x85ebca6b) ^ (i >> 5)).collect();
    let original = buffer(device, D3D12_HEAP_TYPE_UPLOAD, SIZE);
    let mutated = buffer(device, D3D12_HEAP_TYPE_UPLOAD, SIZE);
    write(&original, &data);
    for i in edits {
        data[i as usize] ^= 0xff;
    }
    write(&mutated, &data);
    let hashes = buffer(device, D3D12_HEAP_TYPE_DEFAULT, HASH_WORDS);
    let flags = buffer(device, D3D12_HEAP_TYPE_DEFAULT, FLAG_WORDS);
    let clear = buffer(device, D3D12_HEAP_TYPE_UPLOAD, HASH_WORDS);
    write(&clear, &[CANARY; HASH_WORDS]);
    let result = buffer(device, D3D12_HEAP_TYPE_READBACK, HASH_WORDS + FLAG_WORDS);
    // SAFETY: all buffers, pipeline objects and commands remain live through
    // the signal. Buffer accesses below are bounded by the fixture sizes.
    let (words, calls) = unsafe {
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
            Type: kind, ..Default::default()
        }).unwrap();
        let alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).unwrap();
        let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &alloc, Some(pso)).unwrap();
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        let uav = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        for (out, n) in [(&hashes, HASH_WORDS), (&flags, FLAG_WORDS)] {
            list.CopyBufferRegion(out, 0, &clear, 0, n as u64 * 4);
            list.ResourceBarrier(&[transition(out, D3D12_RESOURCE_STATE_COPY_DEST, uav)]);
        }
        list.SetComputeRootSignature(root);
        list.SetComputeRootShaderResourceView(1, original.GetGPUVirtualAddress());
        list.SetComputeRootUnorderedAccessView(2, hashes.GetGPUVirtualAddress());
        list.SetComputeRootUnorderedAccessView(3, flags.GetGPUVirtualAddress());
        let dispatch = |c: [u32; 6]| {
            list.SetComputeRoot32BitConstants(0, 6, c.as_ptr().cast(), 0);
            list.Dispatch(c[3], 1, 1);
        };
        let calls = if grouped {
            record(BYTES, spans, &dispatch).0
        } else {
            for s in spans {
                dispatch([s.first, skew, BYTES, s.pieces, 0, 0]);
            }
            spans.len() as u64
        };
        list.ResourceBarrier(&[D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            ..Default::default()
        }]);
        // Mode 1 leaves hashes unchanged. Keep both sets of flags in
        // separate subranges with canaries before, between and after.
        dispatch([0, skew, BYTES, count, OFFSET as u32 * 4, 1]);
        list.SetComputeRootShaderResourceView(1, mutated.GetGPUVirtualAddress());
        dispatch([0, skew, BYTES, count, EDITS_AT as u32 * 4, 1]);
        for (out, offset, n) in [(&hashes, 0, HASH_WORDS), (&flags, HASH_WORDS, FLAG_WORDS)] {
            list.ResourceBarrier(&[transition(out, uav, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            list.CopyBufferRegion(&result, offset as u64 * 4, out, 0, n as u64 * 4);
        }
        list.Close().unwrap();
        queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>().unwrap())]);
        queue.Signal(&fence, 1).unwrap();
        let start = std::time::Instant::now();
        while fence.GetCompletedValue() < 1 {
            assert!(start.elapsed().as_secs() < 20, "card hash run timeout");
            std::thread::yield_now();
        }
        assert_eq!(fence.GetCompletedValue(), 1, "device removed");
        let mut ptr = std::ptr::null_mut();
        result.Map(0, None, Some(&mut ptr)).unwrap();
        let words = std::slice::from_raw_parts(ptr.cast::<u32>(), HASH_WORDS + FLAG_WORDS).to_vec();
        result.Unmap(0, None);
        (words, calls)
    };
    let (hashes, flags) = words.split_at(HASH_WORDS);
    let mut expected = [CANARY; FLAG_WORDS];
    for i in 0..count {
        let has_hash = i != 3;
        let hash = &hashes[i as usize * 4..i as usize * 4 + 4];
        assert_eq!(hash != [CANARY; 4], has_hash, "piece {i}, skew {skew}");
        // HLSL widens both edges to 16 bytes. An edit at one edge
        // can affect two hashes for a skewed allocation.
        let lo = (i * P).saturating_sub(skew) / 16 * 4;
        let hi = ((i + 1) * P - skew).min(BYTES).div_ceil(16) * 4;
        let changed = edits.iter().any(|word| (lo..hi).contains(word));
        expected[OFFSET + i as usize] = u32::from(!has_hash);
        expected[EDITS_AT + i as usize] = u32::from(!has_hash || changed);
    }
    assert!(hashes[count as usize * 4..].iter().all(|&v| v == CANARY));
    assert_eq!(flags, expected, "grouped={grouped}, skew={skew}");
    (words, calls)
}

#[test]
fn initial_card_hash_runs_match_on_warp() {
    // SAFETY: isolated device. Missing WARP or shader support fails CI.
    let device = unsafe {
        let factory: IDXGIFactory4 = CreateDXGIFactory1().unwrap();
        let adapter: IDXGIAdapter = factory.EnumWarpAdapter().unwrap();
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
        device.unwrap()
    };
    let root = card_compare_root_signature(&device).unwrap();
    let pso = pipeline(&device, &root, CARD_COMPARE_WIDE).unwrap();
    for skew in [0, 1, 15, 16, P - 1] {
        let (reference, before) = run(&device, &root, &pso, skew, false);
        let (grouped, after) = run(&device, &root, &pso, skew, true);
        assert_eq!(reference, grouped, "skew {skew}");
        assert_eq!((before, after), (6, 2));
    }
    println!("CARD_HASH_RUNS_WARP_OK 5 skews, 30 -> 10 mode-zero dispatches, hash words, untouched gaps, clean and mutated compare=1 flags matched");
}
