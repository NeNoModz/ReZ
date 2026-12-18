// Execute isolated ScreenProbes histogram tails on WARP. No title or DXR
// required. The Python driver generates all shaders directly from the overlay.
#define NOMINMAX
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_6.h>
#include <wrl/client.h>
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iterator>
#include <string>
#include <vector>

using Microsoft::WRL::ComPtr;
using U = uint32_t;
using Words = std::vector<U>;
using Resource = ComPtr<ID3D12Resource>;
constexpr U GROUPS = 128;
constexpr U BINS = 1024;

void fail(const char* reason) {
    std::fprintf(stderr, "Probe WARP failed: %s\n", reason);
    std::exit(1);
}

#define CHECK(call) do { HRESULT hr_ = (call); if (FAILED(hr_)) { \
    std::fprintf(stderr, "HRESULT %08lx at line %d\n", hr_, __LINE__); fail(#call); } } while (0)

struct Warp {
    ComPtr<ID3D12Device> device;
    ComPtr<ID3D12RootSignature> root;
    ComPtr<ID3D12CommandQueue> queue;
    ComPtr<ID3D12Fence> fence;
    UINT64 sequence = 0;
    bool wave32;

    Warp() {
        ComPtr<IDXGIFactory4> factory;
        ComPtr<IDXGIAdapter> adapter;
        CHECK(CreateDXGIFactory2(0, IID_PPV_ARGS(&factory)));
        CHECK(factory->EnumWarpAdapter(IID_PPV_ARGS(&adapter)));
        CHECK(D3D12CreateDevice(adapter.Get(), D3D_FEATURE_LEVEL_12_0, IID_PPV_ARGS(&device)));
        D3D12_FEATURE_DATA_D3D12_OPTIONS1 options{};
        CHECK(device->CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS1, &options, sizeof(options)));
        if (!options.WaveOps || options.WaveLaneCountMin == 0 || options.WaveLaneCountMin > 32 ||
            options.WaveLaneCountMax < options.WaveLaneCountMin)
            fail("WARP must supply wave operations at <=32 lanes");
        wave32 = options.WaveLaneCountMax >= 32;
        std::printf("WARP wave range %u..%u. Candidate %s. References CPU and per-lane GPU%s.\n",
            options.WaveLaneCountMin, options.WaveLaneCountMax,
            wave32 ? "forced Wave32" : "native width <=32",
            wave32 ? " and original two-wave tail" : " (original requires Wave32)");
        D3D12_ROOT_PARAMETER parameters[2]{};
        parameters[0].ParameterType = D3D12_ROOT_PARAMETER_TYPE_SRV;
        parameters[1].ParameterType = D3D12_ROOT_PARAMETER_TYPE_UAV;
        D3D12_ROOT_SIGNATURE_DESC desc{};
        desc.NumParameters = 2;
        desc.pParameters = parameters;
        ComPtr<ID3DBlob> bytes;
        CHECK(D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &bytes, nullptr));
        CHECK(device->CreateRootSignature(0, bytes->GetBufferPointer(), bytes->GetBufferSize(),
                                         IID_PPV_ARGS(&root)));
        D3D12_COMMAND_QUEUE_DESC cfg{};
        CHECK(device->CreateCommandQueue(&cfg, IID_PPV_ARGS(&queue)));
        CHECK(device->CreateFence(0, D3D12_FENCE_FLAG_NONE, IID_PPV_ARGS(&fence)));
    }

    Resource buffer(D3D12_HEAP_TYPE type, size_t words, D3D12_RESOURCE_STATES state) {
        D3D12_HEAP_PROPERTIES heap{};
        heap.Type = type;
        D3D12_RESOURCE_DESC desc{};
        desc.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER;
        desc.Width = words * sizeof(U);
        desc.Height = desc.DepthOrArraySize = desc.MipLevels = desc.SampleDesc.Count = 1;
        desc.Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
        if (type == D3D12_HEAP_TYPE_DEFAULT) desc.Flags = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        Resource result;
        CHECK(device->CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state,
                                             nullptr, IID_PPV_ARGS(&result)));
        return result;
    }

    Resource upload(const Words& data) {
        auto result = buffer(D3D12_HEAP_TYPE_UPLOAD, data.size(), D3D12_RESOURCE_STATE_GENERIC_READ);
        void* mapped = nullptr;
        CHECK(result->Map(0, nullptr, &mapped));
        std::memcpy(mapped, data.data(), data.size() * sizeof(U));
        result->Unmap(0, nullptr);
        return result;
    }

    void run(const std::string& name, const Words& inputs, const Words& init, const Words& expected) {
        std::ifstream file("bin/" + name + ".dxil", std::ios::binary);
        std::vector<char> shader((std::istreambuf_iterator<char>(file)), std::istreambuf_iterator<char>());
        if (shader.empty()) fail("missing test DXIL");
        D3D12_COMPUTE_PIPELINE_STATE_DESC desc{};
        desc.pRootSignature = root.Get();
        desc.CS = {shader.data(), shader.size()};
        ComPtr<ID3D12PipelineState> pso;
        CHECK(device->CreateComputePipelineState(&desc, IID_PPV_ARGS(&pso)));
        const auto input = upload(inputs);
        const auto seeds = upload(init);
        auto bins = buffer(D3D12_HEAP_TYPE_DEFAULT, BINS, D3D12_RESOURCE_STATE_COPY_DEST);
        auto copy = buffer(D3D12_HEAP_TYPE_READBACK, BINS, D3D12_RESOURCE_STATE_COPY_DEST);
        ComPtr<ID3D12CommandAllocator> alloc;
        ComPtr<ID3D12GraphicsCommandList> list;
        CHECK(device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT, IID_PPV_ARGS(&alloc)));
        CHECK(device->CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, alloc.Get(), pso.Get(),
                                        IID_PPV_ARGS(&list)));
        auto transition = [&](D3D12_RESOURCE_STATES before, D3D12_RESOURCE_STATES after) {
            D3D12_RESOURCE_BARRIER barrier{};
            barrier.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
            barrier.Transition = {bins.Get(), D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, before, after};
            list->ResourceBarrier(1, &barrier);
        };
        list->CopyBufferRegion(bins.Get(), 0, seeds.Get(), 0, BINS * sizeof(U));
        transition(D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        list->SetComputeRootSignature(root.Get());
        list->SetComputeRootShaderResourceView(0, input->GetGPUVirtualAddress());
        list->SetComputeRootUnorderedAccessView(1, bins->GetGPUVirtualAddress());
        list->Dispatch(GROUPS, 1, 1);
        transition(D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE);
        list->CopyBufferRegion(copy.Get(), 0, bins.Get(), 0, BINS * sizeof(U));
        CHECK(list->Close());
        ID3D12CommandList* lists[] = {list.Get()};
        queue->ExecuteCommandLists(1, lists);
        CHECK(queue->Signal(fence.Get(), ++sequence));
        HANDLE event = CreateEventW(nullptr, FALSE, FALSE, nullptr);
        if (!event) fail("CreateEventW");
        CHECK(fence->SetEventOnCompletion(sequence, event));
        if (WaitForSingleObject(event, 30000) != WAIT_OBJECT_0) fail("timeout");
        CloseHandle(event);
        CHECK(device->GetDeviceRemovedReason());
        void* mapped = nullptr;
        CHECK(copy->Map(0, nullptr, &mapped));
        const auto words = static_cast<const U*>(mapped);
        for (U j = 0; j < BINS; ++j) {
            if (words[j] != expected[j]) {
                std::fprintf(stderr, "%s bin %u got %u expected %u\n", name.c_str(), j, words[j], expected[j]);
                fail("wrong histogram");
            }
        }
        copy->Unmap(0, nullptr);
    }
};

int main() {
    Warp warp;
    U runs = 0;
    for (U shift : {0u, 12u, 7u, 0xfffffffcu}) {
        const bool fold = shift == 7u || shift == 0xfffffffcu;
        Words inputs(8 + 64 * GROUPS);
        inputs[6] = 1; // table_lists[192/32] -> descriptor 1
        inputs[1] = shift;
        Words init(BINS);
        for (U i = 0; i < BINS; ++i) init[i] = 0xfffffffcu - i % 13;
        Words expected(init);
        U random = 0x425a1457;
        for (U i = 0; i < 64 * GROUPS; ++i) {
            const U lane = i % 64;
            random = 1664525u * random + 1013904223u;
            U key;
            switch ((i / 64) % 8) {
                case 0: key = 65535; break;
                case 1: key = 1; break;
                case 2: key = lane; break;
                case 3: key = lane % 32; break;
                case 4: key = lane < 32 ? 65535 : 9; break;
                case 5: key = (lane % 3 ? 0x40000000u : 0u) + (lane % 4); break;
                case 6: key = random >> 24; break;
                default: key = fold ? random : (random & 511); break;
            }
            if (fold && i < 4) {
                const U edge[] = {0xffffffffu, 0x20000000u, 0x10000u, 0x1ffffu};
                key = edge[i];
            }
            inputs[8 + i] = key;
            if (key == 65535) continue;
            const U offset = 4u * key;
            const uint64_t sum = uint64_t(offset) + shift;
            U byte = std::min<U>(sum > UINT32_MAX ? offset : U(sum), 0x7fffffc0u);
            if (fold) byte %= BINS * sizeof(U);
            if (byte / 4 >= BINS) fail("fixture would overflow UAV");
            ++expected[byte / 4];
        }
        std::vector<std::string> tests = {"scalar"};
        for (std::string shape : {"near", "far"}) {
            if (warp.wave32) tests.push_back(shape + "-original");
            tests.push_back(shape + (warp.wave32 ? "-candidate" : "-portable"));
        }
        for (auto test : tests) {
            if (fold) test += "-fold";
            warp.run(test, inputs, init, expected);
            ++runs;
            std::printf("%s shift=%08x groups=%u histogram=%u matched\n", test.c_str(), shift, GROUPS, BINS);
        }
    }
    std::printf("PROBE_BINS_WARP_OK runs=%u candidate_runs=8 groups_per_run=%u\n", runs, GROUPS);
}
