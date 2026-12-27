# ReZ Twilight · standard DX12 renderer audit and implementation order

**Baseline** [3ee6ba5c](https://github.com/NeNoModz/ReZ/commit/3ee6ba5c241b71e3f43004eda49f069473b2a665a07a1cc961b731c500511c83). Standard renderer only. The source patch adds opt-in instrumentation and offline analysis. It leaves resolution, dispatch counts, pipeline selection, shading rates, queue policy and game settings untouched.

The reported **30–38 FPS at 2560×1440** corresponds to **26.3–33.3 ms** between frames if it describes rendered frames. Reaching 60 rendered FPS would require saving about 9.65–16.67 ms on the critical path. If the reported rate includes generated frames, measure rendered FPS separately first. GPU utilization alone cannot identify the limiting pass, queue overlap, register pressure or memory traffic.

| Review | Evidence |
|---|---|
| [Frame graph](twilight-frame-graph.md) | Standard host path, title phases, shader IDs, dependencies and missing evidence |
| [Shader audit](twilight-shader-audit.md) · [218 DXIL entries](twilight-dxil.csv) | DXV validation, DXC flags, runtime DXIL translation, wave contracts, RDNA3 register and spill checks |
| [Scheduling](twilight-scheduling.md) | AMD queue routing, VRS state, command replay, verification commands and hardware fixtures |
| [Budget worksheet](twilight-budgets.csv) | Four native sizes × five presets. Proposed targets only. Use the [calculator](../tools/twilight_budgets.py) for upscaled rectangles. |

## 1 · First build and measurement

The original Twilight ZIP predates these changes. Use a fresh standard Windows build from this source in an isolated working install. If starting at the unmodified baseline, run `git apply --check ReZ-GPU-timing.patch`, then `git apply ReZ-GPU-timing.patch`. Skip both in the edited tree. From the repository root in an x64 MSVC developer PowerShell with DXC and the project's normal prerequisites, run

```powershell
cargo test --locked -p rez-gpu --lib
./scripts/BUILD_AMD.ps1 -CpuTarget x86-64-v3
```

Use the new build artifact's `rez-engine.exe`, matching `build-info.json` and both shader directories under the test copy's `versions/v1.0.0/`. Copy this tree's `scripts/engine-switches.txt` to that version's `scripts/` directory. Keep existing launch scripts, game data and launcher. Close all launcher instances before each change. From the test copy's root, preserving your usual AMD settings, run in a fresh PowerShell window

```powershell
Remove-Item Env:REZ_GPU_TIMING, Env:REZ_CARD_TIMES, Env:REZ_RECORD -ErrorAction SilentlyContinue
$env:REZ_PASS_TIMES = '1'
$env:REZ_PERF_OVERLAY = '1'
./Start-Twilight-AMD.cmd  # or ./ReZ-Launcher.exe if that is the normal baseline
```

Use the **same** entry point for A/B. The AMD script also enables the optional guarded GI pair. Check for the render phase hook and `GPU passes ms/rendered frame` in the runtime log. F9 cycles Off / Simple / Full. The new panel is in Full. Hiding it leaves collection active for the run. To disable collection, close ReZ, remove both variables or close the shell, then relaunch. Do not set `REZ_GPU_TIMING` even to zero. Its presence disables late submission. Do not mix profiling modes in scored runs.

### What the patch measures

| Changed file | Implementation |
|---|---|
| `apps/rez/src/hooks.rs` | Reuse the existing matching-build phase callback when explicitly enabled. Serial and parallel recording use thread-local scopes. Missing build table or failed hook falls back to program/target and host labels. Phase numbers describe identity, not order. |
| `crates/rez-gpu/src/draw.rs`, `cardzones.rs` | Reuse timestamp heaps, READBACK mappings and flight completion. Coalesce consecutive bindings of the same phase or known compute family. Give a known shader precedence over its enclosing phase. Unscoped draws/dispatches fall back to existing target or program labels. Preserve existing detailed binding boundaries in Tracy or card times mode. |
| `crates/rez-gpu/src/fsr.rs`, `xess.rs`, `dlss.rs`, `sharpen.rs` | Add the missing FSR boundary and delimit SDK work, DLSS Ray Reconstruction and sharpening from subsequent work. These measure recorded GPU commands. They cannot split a vendor runtime's internal passes or track independent queues. |
| `crates/rez-gpu/src/host.rs`, `cardzones/pass_times.rs` | Per-list `EndQuery(TIMESTAMP)`, one final mark and batched `ResolveQueryData` via the existing path. No added CPU waits, fences or flushes. Aggregate after flight completion. Convert using the corresponding queue's frequency. Roll over on the renderer's one-second cadence. |
| `crates/rez-gpu/src/overlay/perf.rs`, `locales/{en,es}.json` | Top five logical queue/pass rows in F9 Full, empty and partial states. The log reports the retained ranking, frame count, frequencies and latest SDK sizes when available. |
| `scripts/engine-switches.txt`, `crates/rez-gpu/src/pipeline/manifest.rs` | Forward the new switch and two existing command-trace switches. Exclude these diagnostics from warm pipeline identity. No new title PSOs. |

G is the graphics route. C is the logical compute route, normally another DIRECT queue on AMD. Each value is completed ticks × 1000 / queue Hz / title frames in the reporting window. The windows can straddle frames in flight. **Never sum the two queues** or subtract that total from frame time. Use the queue timeline to identify the critical path. Ignore warm-up and mode transitions. The latest SDK size cannot prove any particular pass's extent.

A label covers a stretch of commands, possibly including clears, barriers, indirect setup or copies before the next mark. Consecutive variants can share a family. These are exclusive labels per interval, not inclusive parent totals. Light mode omits standalone uploads, dedicated copy queue, inter-list gaps, synchronously waited submissions, standalone frame generation and presentation work. Inspect those separately in PIX/RGP. A title list allows 255 marks in light mode, then drops the ambiguous tail from the new report. Each queue retains up to 512 names per interval. Allocation failures, overflow, backwards counters and unusable clock rates with data mark a window partial. Empty windows clear the prior ranking. Missing work has unknown cost. Measure observer overhead before trusting small differences.

## 2 · Decide what can actually scale

ReZ translates a guest command stream. An output-sized allocation may be used with a viewport, sparse work list, smaller mip, one checkerboard parity or a 3D grid. **No previously full-output pass is certified safe to halve from source alone.**

For each active shader, collect a separate resource capture on the title build. Store queue, list, submission, guest phase, PSO and selected DXIL, viewport/scissor, resource generation, format, subresource, valid rectangle, input/output extents, direct groups or actual GPU-written indirect arguments, group dimensions, history inputs, consumers and synchronization. Use `crates/rez-gpu/src/passrec.rs` (diagnostics) and PIX for unresolved aliases/bindless views. Compare the same scenario to a timing run. Classify each invocation as output, render, subgrid, volume, sparse or unknown. Never infer a half-sized dispatch from its thread-group size.

| Family | First trial if expensive | Guard and implementation site |
|---|---|---|
| Depth, G-buffer, motion, normals, cutouts, decals | Keep visibility and geometry at title resolution. Look for exact reductions in redundant material or tile work. | `draw.rs`, `indirect.rs`, decal hashes in the graph. Require identical coverage, depth, IDs and velocity. |
| RT structures, cascades and local shadows | Profile builds separately. Preserve map resolution. Compare existing full, sparse, checkerboard and temporal variants on compatible inputs. | `rt.rs`, `shader_replace.rs`, `shaders/replace-amd/191ecaed66eea3b1.compute.hlsl` and temporal IDs in the shader audit. Preserve tile flags, history, alpha tests and candidate limits. |
| Reflection trace and shading | First reduced-rate candidate for rough surfaces if capture proves dense rays. Use a parity-aware ray producer, shading and full-grid reconstruction. Keep mirror, thin edges and unstable hits full rate. | `41d9434155880e8a` and `6d7fe7745ab9c6d8` produce hit records. Identify the ray-list writer, all bins and shading consumers first. Never interpolate primitive IDs or reduce only the trace count. Reproject shaded radiance using hit distance and roughness. |
| Probe GI and Final Gather | Compare active replacement vs translated PSO. Prefer a verified checkerboard writer. Retain probe coverage and reconstruct lighting before its first dense consumer. | `indirect.rs::bound_split`, `shader_replace.rs`, shared `2dc364df5d3278b8` and `940c2635dc1312f4`. Preserve SSS, translucent and opaque contracts, group base and tile records. The half-res output of `34fb51b8a0312e82` represents only one field. |
| Froxels, clouds and water | Measure cells and steps. Reduce XY only on a proven dense grid, retaining Z mapping, water and portal classification. | Shared `volumetric_froxel_march.hlsli` and active translated counterparts, `6871d6e4b3ac9a10`, `a10179ab7eda0dc3`, `926c46bab3b86bd6`. Some paths are already reduced. Reconstruct scattering and transmittance with depth and medium boundaries. |
| Ambient occlusion | No standalone SSAO/GTAO pass verified. If found as an independent dense field, try half width and height with depth/normal bilateral resolve and temporal rejection. | First trace producer, packed channels, depth mip and lighting consumers in `passrec.rs`. Do not rescale bent-normal inputs, contact shadows or combined GI on a name match. |
| Denoise, post and upscale | Preserve final lighting, depth, FSR/XeSS/DLSS outputs, sharpen, HDR, text and HUD at required extents. Only trial a verified independent low-frequency bloom/blur intermediate. | `fsr.rs`, `xess.rs`, `dlss.rs`, `rr.rs`, `sharpen.rs`, `hdr.rs`, `host.rs`. Keep jitter, exposure, motion scale, reactive masks, UI composition, FG and output geometry. |

## 3 · Resolution-aware policy, proposed only

Use active output area O and pre-upscale render area R in pixels, excluding allocation padding. Choose a base fraction b from the table. Set `factor = min(1, sqrt(O × 2073600) / R)`. For nonzero b target `max(0.25, b × factor)` of a full XY sample grid. This gives a sublinear sample budget at higher native resolutions. If upscaling already brought the render grid below the cap, the extra resolution penalty disappears. Use checked wide area products and f64 for the ratio. Missing sizes, supersampling, unknown mapping or a pre-reduced effect keep the original route. No dynamic FPS controller.

| Launcher / key | RT reflections | GI | Volume XY | AO |
|---|---:|---:|---:|---:|
| Max FPS / low | off | 25% | 25% | 25% |
| Performance / performance | off | 50% | 50% | 50% |
| Balanced / medium | 50% | 75% | 75% | 75% |
| Quality / high | 100% | 100% | 100% | 100% |
| Custom | preserve | preserve | preserve | preserve |

These are initial cost targets before the factor, not observed gains or literal dispatch multipliers. Keep RT off when the level or adapter disables it. Never introduce optional rays to fill a budget. Round to the smallest **validated** coverage at or above the target. Typical choices are full, 50% checkerboard and 25% half width × half height. If a tier lacks a compatible producer/reconstructor, choose higher coverage or baseline. Do not skip records, shrink an existing sparse list, or treat a stride, probe count or froxel Z as a linear render scale. Quality stays on the original route until its visual gate passes. Custom overrides survive restarts and always take precedence.

| Native example | Factor | Balanced reflection / GI target | 16² tiles | Full Gather bound | Minimum 65,535-group records |
|---|---:|---:|---:|---:|---:|
| 1920×1080 | 1.000 | 50 / 75% | 8,160 | 65,280 | 1 |
| 2560×1440 | 0.750 | 37.5 / 56.25% | 14,400 | 115,200 | 2 |
| 3440×1440 | 0.647 | 32.35 / 48.53% | 19,350 | 154,800 | 3 |
| 3840×2160 | 0.500 | 25 / 37.5% | 32,400 | 259,200 | 4 |

Compute the bound as `ceil(w/16) × ceil(h/16) × 8` on the **render** rectangle. All four examples fit the current four-record capacity of 262,140. Actual counts are GPU-written. Test 3840×2400, 4096/4097-wide boundaries and 5120×1440 with `crates/rez-ultrawide/src/tiles.rs`. Keep `REZ_GI_WIDE_GATHER` a capacity choice. Verify edge tiles and packed coordinates for odd sizes. Run `python tools/twilight_budgets.py --output 3840 2160 --render 2560 1440` for a 4K output with a 1440p input.

## 4 · Commit boundaries for later implementation

1. **Metadata only.** Add `crates/rez-gpu/src/effect_budget.rs`, register in `lib.rs`. Pure policy inputs are build, effect ID, capabilities, validated modes, preset, actual size, active coverage and overrides. Return original or a named supported variant and reason. Test all CSV rows, invalid inputs, transitions and forced fallbacks. Log decisions before enabling any alternate work.
2. **Configuration.** Keep four existing levels in `launcher/src-tauri/src/levels.rs`. Wire versioned optional policy fields through `launcher/src-tauri/src/lib.rs::put_level`, config/profile persistence, `launcher/ui/app.js` and `launcher/src-tauri/src/f10.rs`. Custom currently represents individual choices. Persist overrides explicitly. Clear only managed fields on Apply. Preserve output size independently of picture shortcuts. Show requested/effective quality, restart semantics and fallback reasons in `crates/rez-hle/src/settings/menu.rs`, `settings/menu/view.rs` and both locales. Add validated controls to `scripts/ENV_AMD.ps1` and the switch list. Include PSO-affecting choices in cache identities.
3. **Prove one producer and all consumers.** Add one allowlisted variant in `shader_replace.rs` and `apps/rez/build.rs`. Keep `.views`, `.interface`, descriptor heaps, group base and indirect writer/consumer contracts consistent. Start with identical output, deterministic readback and rollback tests. Route unknown hashes, unsupported hardware or missing resources to the original path before any reduced work is recorded.
4. **Reconstruct before consumption.** Add `crates/rez-gpu/src/effect_resolve.rs` and a host compute shader under `shaders/`. Own scratch and history per view, effect and generation. Track through `hostmem.rs`, `host.rs` and `barriers.rs`, retiring only after the relevant fences. Match depth convention, jitter, motion units, exposure and HDR encoding. Start with a 3×3 bilateral gather on compatible depth and normals. Reject invalid history, clamp reprojected radiance to current neighborhood bounds, handle missing taps conservatively and force full-rate refresh on first use, cuts, resize, parity changes or dropped history. Retain full-resolution writes wherever a consumer expects them. Include resolve cost and VRAM in the comparison.
5. **Scheduling separately.** Follow the scheduling audit. Only after dependency capture, issue a graphics producer signal, compute wait before first read, compute completion signal and graphics wait before the first dependent consumer. Keep independent graphics between them. Trial a shadow-mask denoiser after shadow writes alongside unrelated opaque work, or froxels after light lists alongside independent surface shading. Test AO only after depth/normals are complete with an actual pre-lighting overlap window. Defer late post, temporal resolves and SDK upscalers with immediate consumers. Reject cycles, untracked aliases, missing motion/history fences and bandwidth contention. VRS applies to eligible raster pixel shading only.

## 5 · Acceptance and rollback

- Capture reference, timing-only and candidate separately. Hold driver, shader hashes, weather, route, camera, cap, upscaler, RT and cache warmth fixed. Disable FG, dynamic resolution and VSync where possible. At each output compare native when supported and one fixed FSR/XeSS mode. Log actual render size. Repeat with FG separately. Keep shared-memory and covering trials off.
- Use three or more alternating matched run pairs after warm-up. Include dense traffic, foliage and sunset shadows, wet streets, water and fog. Record rendered median, p95/p99, critical-path GPU duration, VRAM budget/local residency and discontinuities. Compare against baseline-to-baseline variance. Reject unrepeatable wins, hitch or memory regressions, GPU errors and visual defects.
- Run the command replay gates in the scheduling audit on every step. Require exact CPU planning parity on identical inputs. Verify host dependencies separately. For instrumentation and exact shader changes require identical deterministic images and resource outputs. For reduced sampling compare paired static and motion sequences including disocclusion, foliage, thin edges, specular stability and HUD. Preserve an off switch per experiment. Roll back if any gate fails.

### Verification here

Five standalone timing tests passed. Seven command replay tests passed, with the writer child intentionally ignored at top level and run by its parent. Synthetic and stress replays completed. The synthetic trace verified 14,400 events, 2,048 barrier batches, 4,096 layout lookups and 64 queue requests, **zero dispatches**. No matching real gameplay trace was available. No claim of real-frame parity.

Windows MSVC-target Rust type checking passed for engine and GPU binary/test targets in an isolated Linux-hosted check tree using native build-script stubs, a system allocator substitute and pure Rust BLAKE3. This does not exercise native linking, Windows D3D12 execution or FPS. The F9 fixture uses synthetic data and substitute fonts. The shader inventory is from the shipped baseline. The timings code has not been run on a physical GPU.
