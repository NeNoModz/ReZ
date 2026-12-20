//! Execute the actual cs_5_1 instance pass on WARP. Names and host VAs here
//! are just data: neither DXR support nor dereferencing a fake VA is needed.
use super::{INSTANCES_ROOT, instance_lookup, instance_source, pass, transition};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

fn run(
    device: &ID3D12Device,
    shader: &str,
    src: &[u32],
    table: &[u64],
    directory: &[u32],
    control: u32,
) -> Vec<u32> {
    let pipeline = pass(device, "test instance lookup", shader, &INSTANCES_ROOT).expect("INSTANCES PSO");
    let srv_table = src.len().next_multiple_of(64);
    let srv_directory = (srv_table + 2 * table.len()).next_multiple_of(64);
    let mut input = vec![0u32; srv_directory + directory.len().max(4)];
    input[..src.len()].copy_from_slice(src);
    for (i, &word) in table.iter().enumerate() {
        input[srv_table + 2 * i] = word as u32;
        input[srv_table + 2 * i + 1] = (word >> 32) as u32;
    }
    input[srv_directory..srv_directory + directory.len()].copy_from_slice(directory);
    // Source has three words of bias, ensuring the shader really uses it.
    let count = (src.len() - 3) / 16;
    let array_at = (16 * count).next_multiple_of(64);
    let out_words = array_at + count;
    let bytes = 4 * out_words as u64;
    let constants = [count as u32, directory.len() as u32, 12, control];
    let buffer = |kind, size, flags, state| {
        let heap = D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: size,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: flags,
            ..Default::default()
        };
        let mut result: Option<ID3D12Resource> = None;
        // SAFETY: live device, valid buffer parameters and out pointer.
        unsafe {
            device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut result).unwrap();
        }
        result.unwrap()
    };
    let upload = buffer(
        D3D12_HEAP_TYPE_UPLOAD, (input.len() * 4) as u64, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ,
    );
    let output = buffer(
        D3D12_HEAP_TYPE_DEFAULT, bytes, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_DEST,
    );
    let result = buffer(D3D12_HEAP_TYPE_READBACK, bytes, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST);
    let mut words = vec![0u32; out_words];
    // SAFETY: buffers are sized above, including the unused gap around the miss
    // counter. All objects stay alive until the list's completion fence signals.
    unsafe {
        let mut ptr = std::ptr::null_mut();
        upload.Map(0, None, Some(&mut ptr)).unwrap();
        std::ptr::copy_nonoverlapping(input.as_ptr(), ptr.cast::<u32>(), input.len());
        upload.Unmap(0, None);
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
            Type: kind, ..Default::default()
        }).unwrap();
        let alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).unwrap();
        let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &alloc, Some(&pipeline.pso)).unwrap();
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        // The guaranteed zero first word gives the miss counter a known start.
        assert_eq!(input[0], 0);
        let counter_byte = 4 * (16 * count) as u64;
        assert!(16 * count + 4 <= array_at);
        list.CopyBufferRegion(&output, counter_byte, &upload, 0, 4);
        list.ResourceBarrier(&[transition(&output, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
        list.SetComputeRootSignature(&pipeline.root);
        list.SetComputeRoot32BitConstants(0, 4, constants.as_ptr().cast(), 0);
        let src_gpu = upload.GetGPUVirtualAddress();
        let dst_gpu = output.GetGPUVirtualAddress();
        list.SetComputeRootShaderResourceView(1, src_gpu);
        list.SetComputeRootShaderResourceView(2, src_gpu + 4 * srv_table as u64);
        list.SetComputeRootShaderResourceView(3, src_gpu + 4 * srv_directory as u64);
        list.SetComputeRootUnorderedAccessView(4, dst_gpu);
        list.SetComputeRootUnorderedAccessView(5, dst_gpu + counter_byte);
        list.SetComputeRootUnorderedAccessView(6, dst_gpu + 4 * array_at as u64);
        list.Dispatch((count as u32).div_ceil(64), 1, 1);
        list.ResourceBarrier(&[transition(&output, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
        list.CopyBufferRegion(&result, 0, &output, 0, bytes);
        list.Close().unwrap();
        queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>().unwrap())]);
        queue.Signal(&fence, 1).unwrap();
        let start = std::time::Instant::now();
        while fence.GetCompletedValue() < 1 {
            assert!(start.elapsed().as_secs() < 15, "instance pass fence timeout");
            std::thread::yield_now();
        }
        assert_eq!(fence.GetCompletedValue(), 1, "WARP device removed");
        result.Map(0, None, Some(&mut ptr)).unwrap();
        std::ptr::copy_nonoverlapping(ptr.cast::<u32>(), words.as_mut_ptr(), out_words);
        result.Unmap(0, None);
    }
    words.drain(16 * count + 1..array_at);
    words
}

#[test]
fn instance_lookup_matches_on_warp() {
    // SAFETY: standalone DXGI factory, adapter and D3D12 device.
    let device = unsafe {
        let factory: IDXGIFactory4 = CreateDXGIFactory1().expect("DXGI");
        let adapter: IDXGIAdapter = factory.EnumWarpAdapter().expect("WARP adapter required");
        let mut d: Option<ID3D12Device> = None;
        D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut d).expect("WARP device required");
        d.unwrap()
    };
    let mut keys: Vec<u64> = (1..1000u64).map(|i| (i << 32) | i.wrapping_mul(65537)).collect();
    keys.extend([0, 1, 1, u64::MAX, 1 << 32, 0xffff_ffff]);
    keys.sort_unstable();
    let addresses: Vec<_> = (0..keys.len()).map(|i| {
        u64::MAX - 255 - (i as u64 * 0x31b4_ad00)
    }).collect();
    let mut offsets: Vec<u32> = (0..keys.len()).map(|i| if i % 3 == 0 { u32::MAX } else { i as u32 * 16 }).collect();
    offsets[1] = 0xffff_ffe0;
    let table: Vec<_> = keys.iter().zip(&addresses).flat_map(|(&k, &a)| [k, a]).collect();
    let packed = instance_lookup::pack(&table, &offsets).expect("packed test table");
    let split = instance_lookup::pack_with(&table, &offsets, true).expect("split test table");
    let mut queries = keys.clone();
    queries.extend([2, 3, 4, u64::MAX - 1, 1 << 48, 17 * (1 << 32)]);
    let mut source = vec![0u32; 3];
    let mut expected = Vec::new();
    let mut array = Vec::new();
    let mut misses = 0;
    for (i, key) in queries.iter().copied().enumerate() {
        let mut d: [u32; 16] = std::array::from_fn(|j| 0xfd01_0037 ^ ((16 * i + j) as u32 * 7193));
        d[14] = key as u32;
        d[15] = (key >> 32) as u32;
        source.extend(d);
        d[13] &= 0x0fff_ffff;
        let mut copy = u32::MAX;
        if key != 0 {
            let j = keys.partition_point(|&k| k < key);
            if keys.get(j) == Some(&key) {
                d[14] = addresses[j] as u32;
                d[15] = (addresses[j] >> 32) as u32;
                copy = offsets[j];
            } else {
                d[12] &= 0x00ff_ffff;
                d[14] = 0;
                d[15] = 0;
                misses += 1;
            }
        }
        expected.extend(d);
        array.push(copy);
    }
    expected.push(misses);
    expected.extend(array);
    for (hash, diagnostics, packed_table) in [
        (false, false, None),
        (true, true, Some(&packed)),
        (true, false, Some(&packed)),
        (true, false, None),
        (true, true, Some(&split)),
        (true, true, None),
    ] {
        let shader = instance_source(hash, diagnostics);
        let (t, o, control) = if let Some(p) = packed_table {
            (&p.table, &p.directory, p.control)
        } else {
            (&table, &offsets, 0)
        };
        let actual = run(&device, &shader, &source, t, o, control);
        expected[queries.len() * 16] = if !hash || diagnostics { misses } else { 0 };
        assert_eq!(actual.len(), expected.len());
        for (word, (&a, &e)) in actual.iter().zip(&expected).enumerate() {
            assert_eq!(a, e, "hash={hash} diagnostics={diagnostics} control={control} word={word}");
        }
    }
    println!("WARP matched {} instances, offsets, masks, transforms and {misses} diagnostic misses in six modes", queries.len());
}
