# Twilight DX12 queue and shading-rate experiments

Twilight can test AMD async compute through the existing standard D3D12 translation path. Tier 2 variable rate shading (VRS) needs a separate, pass-specific implementation. Keep both off by default on AMD and test each against the same Twilight engine build and shader pack. Apply one change per run. Keep the rest of the rendering settings, streaming behavior and queue ordering fixed.

## AMD async compute

The engine already has two host queues for title work and a separate path for settled uploads. The guest graphics queue uses host DIRECT. The guest compute queues share a second host queue, also DIRECT by default on AMD. This second queue is independent even in the comparison build. `REZ_ONE_QUEUE=1` instead folds guest compute onto the graphics queue and is a diagnostic control. The current `REZ_ASYNC_COMPUTE` implementation tests the AMD exclusion before reading the requested value, so `=1` cannot activate a COMPUTE queue on AMD today. The source comment's NVIDIA result is vendor-specific and cannot establish an AMD gain. See [queue selection](../crates/rez-gpu/src/queues.rs#L75), [device creation](../crates/rez-gpu/src/host.rs#L2519) and [Microsoft queue synchronization](https://learn.microsoft.com/en-us/windows/win32/direct3d12/user-mode-heap-synchronization).

| File | Planned change and checks |
| --- | --- |
| `crates/rez-gpu/src/queues.rs`, `host.rs` device creation | Extend the existing policy to recognize explicit `REZ_ASYNC_COMPUTE=1` on an AMD adapter. Keep AMD unset/off on the second DIRECT queue and preserve existing non-AMD release defaults. `REZ_ONE_QUEUE=1` wins. Establish the effective queue type from the selected adapter and the queue creation result before creating any typed allocators or lists. Log adapter, requested mode, actual types, and any fallback reason. Use the DIRECT baseline when COMPUTE creation fails before recording. Once lists have been recorded, switching queue type requires restarting in the baseline mode. |
| `crates/rez-gpu/src/allocators.rs`, `list.rs`, `queue.rs`, `host.rs` submission | Audit allocator, list and execution queue type at creation, reuse and submit. Follow thin reconstruction, value-wait cuts, repeated lists, standalone preludes and tails, null-queue execution, and synchronous submit/settle. Those paths can run through graphics even when the title list was declared compute. Either prove each reachable path executes compatible lists with preserved order, or exclude the configuration before the first list is recorded. Settle or reject any remaining mixed-type path before enabling the experiment. In particular, leave `REZ_GPU_TIMING` unset for the primary trial because its presence disables late submission. Keep `REZ_SUBMIT_AHEAD` off and stock send-prepared behavior fixed while testing. |
| `crates/rez-gpu/src/barriers.rs`, `host.rs` preludes, `copyback.rs` and `copyback/readbacks.rs` | Reuse the existing compute sanitizer and validate every legacy/enhanced barrier emitted on the path. Check sync/access/layout legality and actual resource state at both sides of graphics/compute handoffs, including depth/color twins, texture readbacks, setup, alias lifetime, copy states and shader stage visibility. A queue-compatible state change must be ordered with the producer and consumer. Stripping a graphics-only bit is insufficient when it would drop a real dependency or change the resource's state incorrectly. Leave graphics-only sends, shading-rate images and present work on DIRECT. |
| `crates/rez-gpu/src/host.rs`, `queues.rs`, `cardzones.rs` | Keep guest queue signals, bottom-of-pipe value writes, title/fetch/setup waits, copy/graphics sends, readback lifetimes, and unknown bindless dependencies intact. Test both producer directions and missing-resource-knowledge fallback. Keep the queue DAG acyclic and signals monotonic within their existing scope. Match fence completion to allocator/list and memory retirement. Use existing per-queue zones and wait reasons to identify where the real queue overlaps useful graphics work. Extra queue activity can be paid for by copy fences, cache contention or graphics starvation. Promote only if whole-frame results improve. |

This trial changes where existing guest compute runs. It does not relocate arbitrary graphics-list dispatches, remove conservative waits, alter guest timing assumptions, or increase outstanding frame count. Keep resource transitions and queue waits as separate obligations. [D3D12 enhanced barriers](https://microsoft.github.io/DirectX-Specs/d3d/D3D12EnhancedBarriers.html) · [Existing host order and submission](../crates/rez-gpu/src/host.rs#L10886) · [Compute barrier adaptation](../crates/rez-gpu/src/barriers.rs#L1095)

## Tier 2 VRS

The guest list's shading-rate method is intentionally ignored today. A Twilight-owned rate image can be a separate host experiment without reverse mapping that guest call. VRS changes pixel shading resolution and is a visual trade-off, not a guaranteed native FPS or VRAM win. Establish correctness with all tiles at 1×1 before enabling any coarse shading. [Current guest hook](../crates/rez-gpu/src/list.rs#L2966) · [Microsoft VRS feature guide](https://learn.microsoft.com/en-us/windows/win32/direct3d12/vrs) · [D3D12 VRS specification](https://microsoft.github.io/DirectX-Specs/d3d/VariableRateShading.html)

| File | Planned change and checks |
| --- | --- |
| `crates/rez-gpu/src/host.rs`, `lib.rs`, new `crates/rez-gpu/src/vrs.rs` | Probe `D3D12_FEATURE_D3D12_OPTIONS6` on the selected device and require Tier 2, known nonzero `ShadingRateImageTileSize`, `ID3D12GraphicsCommandList5`, and a working resource/write path. Keep the policy off on all devices unless explicitly requested for the trial. Use one bounded image per live slot only if the previous use is fence-protected. At creation use a nonarray nonmipped `TEXTURE2D`, one sample, `DXGI_FORMAT_R8_UINT` on a DEFAULT heap, unknown layout, and only legal flags such as `ALLOW_UNORDERED_ACCESS` for UAV output. Its dimensions are ceiling-divided from the actual draw target by the queried tile size, anchored at target origin rather than display or viewport origin. Use R8 UAV writes only after checking format support, otherwise use a copy for the all-1×1 setup. Choose a fresh generation or skip VRS on resize, slot pressure, unsupported format, interface or allocation failure. |
| `crates/rez-gpu/src/draw.rs`, `list.rs`, `host.rs` list lifecycle | Use capture-verified identity of one expensive known opaque pixel pass, matching pixel/merged pipeline identity, target format and extent, viewport coverage, depth/blend state and sample count. Do not guess using a draw count or resolution alone. Start with unambiguous direct draws and explicitly exclude indirect/mesh, transparent/alpha-tested, UI, text, foliage, thin details, depth/motion/reactive masks, shadows, reflections and upscaler or frame-generation passes. Scope the state around eligible draws on DIRECT only. Set base rate 1×1 with combiner 0 passthrough and combiner 1 override when binding the host image. Unbind the image and restore 1×1 with both combiners passthrough before an ineligible draw or list close. Check replay/reset/cut paths cannot inherit stale state. Do not change ignored guest slot 124 in this trial. |
| `crates/rez-gpu/src/vrs.rs`, proposed `shaders/vrs_mask.hlsl`, `barriers.rs`, `host.rs` list lifetime | Create the first all-1×1 image with a deterministic copy and keep it unchanged after upload. For a later coarse experiment use only known complete inputs already available before the scoped draw. Require conservative tile evidence from reliable edge/depth, detail, motion and disocclusion information. If input provenance, coverage, frame history, layout, producer readiness, or boundaries are uncertain, write 1×1. Use 2×2 only on known-safe tile interiors, with protected borders and 1×1 fallback at resets/camera cuts. Defer any general fullscreen classification until a useful eligible pass and correct inputs are proven. Build the mask on the same DIRECT ordering path first. Order UAV writes and transition the image to `SHADING_RATE_SOURCE` at the draw. Transition out before rebuilding, ensure producer/consumer order and fence-owned lifetime, and prevent simultaneous read and write. No cross-queue VRS dependency in the first trial. |
| `scripts/engine-switches.txt`, `scripts/ENV_AMD.ps1`, `.github/workflows/twilight.yml` | Propose `REZ_TWILIGHT_VRS=off|1x1|conservative` with unset, malformed and unsupported values taking the no-VRS path, plus startup and draw-use counters for mode, tile size, pass eligibility, shaded tile distribution and fallback. Admit the new switch to the existing startup allowlist and assert it reaches the engine and is reflected in its runtime log. Include DXC/DXV checks if the classifier shader is added. Keep off the default and make 1×1 an explicit diagnostic. |

The 1×1 phase must match the disabled path on identical deterministic outputs, including state reset and frame generation. The first coarse pass requires paired offline pixel comparisons and moving scenes. Look for motion shimmer, disocclusion trails, altered edges, foliage and signage, plus FSR/XeSS and HUD stability. Measure classifier, copy and transition costs against pixel shader invocations, pass time, whole-frame GPU time and native FPS. Report device memory usage and pressure separately. A smaller invocation count does not justify a promotion when the additional work or image regression outweighs it.

## Verification and commands

Use an MSVC x64 developer PowerShell with the repo's Rust toolchain and configured DXC/DXV. The standard checks, replay and pack build have no special renderer features enabled except the explicit tracing check.

```powershell
$PSNativeCommandUseErrorActionPreference = $true
cargo test --locked -p rez-gpu --lib
cargo check --locked -p rez --features command-trace
cargo check --locked -p rez --features diagnostics

rustc --edition 2024 -O --test tools/command_replay.rs -o replay_tests.exe
./replay_tests.exe
rustc --edition 2024 -O tools/command_replay.rs -o command_replay.exe
./command_replay.exe
./command_replay.exe --stress

./scripts/BUILD_AMD.ps1 -CpuTarget x86-64-v3
```

Extend the renderer unit suite for explicit AMD activation and fallback precedence, typed allocator/list reuse, safe queue routing, and Tier 2 capability, dimension, image slot and draw-scope cases. For a new GPU fixture, run the same deterministic workload with two DIRECT queues then DIRECT plus COMPUTE. Use producer/consumer patterns in both directions, texture and buffer barriers, setup/copy/readback and waits between split lists. Verify exact integer readback bytes and enforce a timeout. Use WARP or an adapter that supports the exercised feature. On a device without Tier 2, require a clean fallback and use a Tier 2 hardware fixture to test 1×1 and controlled 2×2 tiles. Enable normal debug-layer validation in separate correctness runs. ReZ disables GPU-based resource-state tracking where available, so its optional GBV mode is additional coverage rather than complete layout/lifetime proof. Check for debug errors, stalls and device removal on both stock and candidate runs. Use `REZ_D3D12_DEBUG=1` and optionally `REZ_D3D12_GBV=1` with Windows Graphics Tools installed; remove the diagnostic variables instead of setting them to zero before performance runs. [Host debug options](../crates/rez-gpu/src/host.rs#L2364) · [Queue and list fixtures](../crates/rez-gpu/src/host/wait_test_support.rs)

### What the command replay covers

The current `REZCPU1` recorder captures normalized global barrier plans/answers, texture-transition and layout lookup facts, draw/dispatch requests, and title Execute/Signal/Wait requests using local identity tokens. The replay recomputes selected CPU planning answers and can check exact event order on identical inputs. It cannot infer actual EXECUTE queue type or GPU overlap; the fence records are title requests, not host waits, completion timestamps, or observed GPU resource contents. Independent playthroughs can produce different order and tokens. Current replay is a regression check, not an async/VRS promotion gate by itself. [Recorder](../crates/rez-gpu/src/command_capture.rs) · [Replay](../tools/command_replay.rs) · [Title Execute capture point](../crates/rez-gpu/src/queue.rs#L809)

For a real trace, build a separate tracing binary and copy `target/amd/rez.exe` as `rez-engine.exe` into an isolated, compatible test install. Trace startup or the workload available within the recorder's event and byte cap. In that install use the updated `scripts/engine-switches.txt` from this patch. It adds `REZ_COMMAND_TRACE` and `REZ_COMMAND_EVENTS` to the startup allowlist. Verify the trace file is populated and ends with a matching `END` footer. Recording adds locks and disk work and is excluded from scored runs.

```powershell
cargo build --locked --profile amd -p rez --features command-trace
$env:REZ_COMMAND_TRACE = Join-Path ([IO.Path]::GetTempPath()) ('twilight-' + [guid]::NewGuid() + '.rzc')
$env:REZ_COMMAND_EVENTS = '32768'
# Start the isolated test install from this same environment, then close the game.
./command_replay.exe $env:REZ_COMMAND_TRACE
Remove-Item Env:REZ_COMMAND_TRACE, Env:REZ_COMMAND_EVENTS
```

If the trial needs stronger offline comparison, extend `command_capture.rs` and `tools/command_replay.rs` together with a new versioned event stream. For identical inputs compare guest work, queue/list types and order, reason-tagged host wait/signal edges, and effective VRS scope/reset state. Require predecessor reachability and resource/allocator retirement invariants while permitting safe changes in host execution order. Preserve bounded recording and tokenized identities. Add positive and deliberately corrupted fixture traces. Prove actual dependency preservation and pixel equality with checked GPU outputs, not trace order alone.

### Hardware A/B

Use the same engine hash, shader hashes, adapter/driver, warmed cache, settings, resolution, upscaler, save and routing. Keep F10 FPS mode off and restart for each launch-time switch. Disable native plug-ins for the baseline and turn off frame generation for rendered-frame comparisons. Record load, same-camera stationary and repeatable driving windows separately. Use three or more alternating pairs, and inspect native frame time median/p95/p99, long frames, process CPU time per rendered frame, GPU busy/idle, per-pass GPU cost and local VRAM usage/budget. Use PIX or Radeon GPU Profiler to inspect fences, overlap, starvation and package settings on a separate diagnostic run. Keep the normal timing path in the scored run. Repeat visual and pacing checks with frame generation and both supported upscalers before promotion.

| Pair | Control | Candidate |
| --- | --- | --- |
| AMD queue | `REZ_ASYNC_COMPUTE=0`, VRS off, stock two host DIRECT queues | `REZ_ASYNC_COMPUTE=1`, VRS off, runtime log confirms true COMPUTE |
| VRS correctness | queue mode fixed and VRS off | same queue mode and proposed `REZ_TWILIGHT_VRS=1x1` |
| VRS quality/performance | same queue mode and VRS off | same queue mode and proposed `REZ_TWILIGHT_VRS=conservative`, only after 1×1 and scoped-pass checks |

A diagnostic one-queue run can help attribute a fault and belongs outside scored pairs. Test a combined mode only after the two independent candidates pass. Keep the controls available for rollback. [PresentMon CSV reference](https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md) · [PIX Timing Captures](https://devblogs.microsoft.com/pix/timing-captures-new/) · [Radeon GPU Profiler](https://gpuopen.com/rgp/)
