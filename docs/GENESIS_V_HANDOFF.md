# REZ Genesis V Alpha 3

Alpha 3 starts from the Alpha 2.2 handoff at `dce71384`. It keeps the same launcher and graphics settings. Use the [Alpha 3 experimental workflow](https://github.com/NeNoModz/ReZ/actions/workflows/genesis-v-alpha-3.yml) to find the build for the commit you are testing. Extract the inner ZIP into a copy of the supported version folder, next to `rez-engine.exe`.

| Priority | Alpha 3 implementation | How to check |
| --- | --- | --- |
| Copy and graphics queue stalls | Bracket copy-fence progress with the graphics or compute queue's calibrated timestamp. Categorize gaps in front of submissions tagged only with a copy wait. Queue signals and waits follow the existing path. | Run `V_COPYTRACE.cmd` and find `Genesis V copytrace` lines. Fields are milliseconds per rendered frame. Pending and cleared are observed time bounds within tagged gaps. Unresolved covers missing samples and ambiguous intervals. A pending fence and CPU delay can overlap. |
| Acceleration structures | Count recorded BLAS and TLAS builds, updates, recurring live destinations, repeated addresses and matching input descriptors within a recording batch. | Run `V_RTSTATS.cmd`. Address and descriptor matches identify candidates for investigation. GPU writes can change the bytes behind the same address, so every build still executes. |
| Final Gather | Identify the actual AMD compute pipeline and export its DXIL with its serialized root signature. The similarly named HLSL in the generic replacement folder is outside the default AMD replacement path. | Capture `2dc364df5d3278b8` and verify the log's replacement and fallback flags. Use those exact bytes for any comparison. A generic HLSL rewrite validated with DXV and reduced static texture-load sites from 15 to 13. It remains outside the AMD build pending a matching capture. |
| Probe and matrix occupancy | The same export covers `39f0e9aeb156a61c` and `f8425d3c03df62a0`. | Capture baseline, probe and matrix separately. On Windows analyze the DXIL and root signature with AMD RGA targeting gfx1101. Record VGPRs, SGPRs, LDS, scratch and wave size. Use Radeon GPU Profiler for occupancy and GPU time on the RX 7800 XT. |
| Cache invalidation | Key probe and matrix translation flags only on their matching shader hashes. The lowering and shader cache use the same eligibility function. Driver pipeline manifests retain the full settings mask and their existing input checks. | Warm Alpha 3 with `V_BASELINE.cmd`, then switch to `V_PROBE.cmd`, `V_MATRIX.cmd` and `V_HOT.cmd`. Compare startup translation hits and misses. The first Alpha 3 launch can rebuild older cache entries due to the source hash. |

The new diagnostics are opt-in. To capture the three compute pipelines, start from a command prompt in the copied version folder and run:

```bat
set "REZ_GENESIS_V_SHADER_SAVE=C:\REZ-Profiles\baseline"
V_BASELINE.cmd
```

For a captured pair on Windows, run RGA from the directory containing the two files:

```bat
rga -s dx12 -c gfx1101 --cs-blob shader.dxil --rs-bin root-signature.bin --isa isa.txt -a stats.csv --livereg live-vgpr.txt
```

Use a separate output folder and fully close the launcher and engine between tests. A matching `Genesis V compute pipeline saved` line prints the result. Capture the same scene with no experimental override at the stock AMD shadow path. Use the existing baseline and independent mode CMDs to compare changes. Record engine hash, shader flags, routes, warmed caches and settings alongside the timings.

CI validates the Windows build, startup controls, shader compiler output, renderer tests and package integrity. Queue costs, physical register use, visible equivalence and native FPS require hardware results from Alpha 3. The Alpha 2.2 observations below are useful for selecting scenes and passes. Keep Genesis IV and Alpha 2.2 available for rollback.

Experimental RX 7800 XT overlay on the same Genesis IV installation used for Alpha 1. No hardware FPS gain has been verified. Keep the working launcher folder for rollback. Engine and GPU experiments default to off for the Genesis V layer. Genesis IV settings remain in effect.

## Verified Alpha 3 package

The Windows build at `49d8f73e44f687d75f7d420cbefc59b9b3bb1663cfd635061ee43981d6e7bc48` passed all 15 launch modes, 218 renderer tests and 116 translator tests. Five renderer and translator tests were ignored. The earlier Windows run caught a shader export rename that could overwrite an existing file. The final build uses publication that fails if the destination exists and passed the regression test. [GitHub Actions run](https://github.com/NeNoModz/ReZ/actions/runs/50654463157)

The downloadable archive was verified against GitHub's digest and all 101 entries in the inner manifest. The inner ZIP SHA-256 is `9a2fe88e031a591c71c2defddc5970ffbfcbc66b25e8bb94c27bc5ddb4292082`. The Actions artifact expires January 3, 2027. [Download Alpha 3](https://github.com/NeNoModz/ReZ/actions/runs/50654463157/artifacts/17377888861)

## Alpha 2.2 measurements and original Alpha 3 priorities · December 20, 2026

**Recorded on Alpha 2.2.** These notes predate the Alpha 3 build. Keep the normal launcher, native image quality, traffic and road streaming, RT, frame pacing, XeSS, FSR and frame generation intact. Focus on rendered FPS on the RX 7800 XT. Keep new work opt-in. No additional user capture is needed to begin.

### What actually ran

All three Series X runs used engine e2cc848d and exited with code 0. The [controls repair](https://github.com/NeNoModz/ReZ/actions/runs/50647807511/artifacts/17374158343) was tested on Windows at bb8e253f. All 13 modes passed the startup harness. The real logs confirm the settings below. Read the engine's requested flags and shader_opt even if launch.json says Experiment none.

| Dec 20 log prefix | Mode | shader_opt | Startup shader hits / misses | Rendered FPS | Delta |
| --- | --- | ---: | ---: | ---: | ---: |
| 092652 | V_BASELINE | 277759 | 24,132 / 0 | 28.65 | Reference |
| 093021 | V_HOT | 1850623 | 0 / 24,096 | 29.02 | +1.3% |
| 093607 | V_ALL | 1850623 | 24,096 / 0 | 30.16 | +5.3% |

These are observations from different gameplay windows. The route and camera were not controlled. Do not claim a speedup. To reproduce, strip ANSI codes, select XeSS reports with pictures shown above 1.7 times presents per second, and average the final 12 qualifying present rates per log. First and last report times in UTC were 16:28:51–16:29:46, 16:34:25–16:35:20 and 16:38:26–16:39:21 respectively. Keep the private logs out of Git.

**Shadow uncertainty.** The user reported replacing the top-level AMD shader directly before all three tests. V_ALL logged “Genesis V shadow unavailable” and fell back to the top-level file. That file may already have been experimental in every run. Its contents were never hashed. Treat the shadow contribution as unknown. Preserve the current file before changing anything. Compare both files against the original package SHA256SUMS.txt and restore this layout in the test copy.

- Stock file at `shader-replace-amd/191ecaed66eea3b1.compute.dxil`
- Trial file at `shader-replace-amd/genesis-v/191ecaed66eea3b1.compute.dxil`

Require “Genesis V shadow variant loaded” for V_SHADOW or V_ALL. Compare V_BASELINE and V_SHADOW separately to isolate shadows. Fully exit both processes between modes, warm each cache, then alternate order on the same save, camera and driving route. Record parked and driving results separately. Do not clear the cache. Keep the original launcher folder for rollback.

### Next work in priority order

1. Correlate copy fence completion with graphics queue timestamps in host.rs, host/copy_progress.rs and cardzones.rs. Earlier IV copy and present gaps overlap. Measure actual blocked time before changing waits.
2. In rt.rs distinguish repeated destination addresses from identical builds. Count candidates first. Reuse only with proven unchanged inputs, flags, resource lifetimes and ordering. Fall back to the original build on uncertainty.
3. Profile Final Gather 2dc364df5d3278b8 in shaders/replace and check the active AMD path. It averaged about 0.705 ms across 44 earlier IV reports. Validate changes with DXV, visual comparisons and GPU timing.
4. Measure register pressure and occupancy for probe and matrix. Smaller translated programs alone do not establish faster GPU execution.
5. Investigate per-shader cache keys in shader_cache.rs and pipeline/manifest.rs. V_HOT incurred 24,096 misses. Prove unaffected shaders remain byte-identical and affected pipelines invalidate correctly before narrowing any key.

Keep the older 27 CPU launcher switches separate. This branch lacks corresponding engine readers. For promotion require repeatable rendered FPS gains without regressions in lows, visuals, streaming or memory stability. The following sections retain previous build and planning history.

## Windows control repair for Alpha 2.2

The older Alpha 2.2 overlay can lose REZ_GENESIS_V in scripts/ENV_AMD.ps1 even while REZ_CARD_TIMES survives. Do not assume the mode worked from timing rows alone. For an existing installation, close ReZ and extract the two files from the Controls Repair artifact next to V_HOT.cmd in the copied version folder. Run REPAIR_V.cmd once. It appends only missing REZ_GENESIS_V and REZ_CARD_TIMES lines to scripts/engine-switches.txt in that copy. New packages run the same check automatically before each test.

Launch V_BASELINE.cmd, choose Play, and exit both game and launcher before running V_HOT.cmd. Verify the Alpha 2.2 build in each runtime.log. Expect probe=false matrix=false on baseline, probe=true matrix=true on hot. On the recorded RX 7800 XT defaults, shader_opt changes from 277759 to 1850623. With custom options, the two values must differ only in bits 19 and 20 (both clear then both set). Warm each mode before measuring. The Windows CI probe uses the production startup filter, parser and shader selection with a stand-in launcher and simulated AMD device. It measures no FPS.

## Original Alpha 2.2 package and source comparison

[Windows build](https://github.com/NeNoModz/ReZ/actions/runs/50644771616) for `e2cc848ddebf686931dafeb5304a1d4371b2723bd9df65ae9f1e05d590d6c793` passed 324 selected Rust tests with six ignored and no failures. Both exhaustive checks passed. [Actions download](https://github.com/NeNoModz/ReZ/actions/runs/50644771616/artifacts/17373604592) expires January 3, 2027. Inner ZIP SHA-256 is `6e3aefece01123aa94613019a80c3eaa85b5afb502024e23865769651e0d862a`. No native FPS uplift has been measured.

Against first ReZ import c54ddac (Bogdy 2.4.0 with early ReZ changes), Git counts 35 modified original files and 24 new files under crates/*/src and apps/rez/src for Rust. 7141 additions / 385339 current lines = 1.85%. 600 removed / 378798 original lines = 0.16%. The renderer and translator together account for 7069 additions / 277808 current lines (2.54%). This includes inline tests and comments and excludes launcher, generated shader variants, SDKs and build tooling. It measures source differences, not original authorship or GPU time. Genesis alone since the pre-Genesis 5b952a3 snapshot accounts for 5547 additions and 509 deletions. These are targeted changes to the existing engine.

## Start here for the two shader trials

Use the quick installation steps below, then V_BASELINE.cmd and V_HOT.cmd. V_HOT enables only the two runtime translator experiments (probe and matrix). Fully exit both processes before switching. Record the same route with identical warmup. For attribution run V_PROBE.cmd and V_MATRIX.cmd separately. No exported files or manual shader replacements are required. Restore any manually replaced stock shadow from backup before comparing against the original renderer. Keep all other launcher settings fixed, especially the upscaler and FG. First launches can rebuild caches. Check the build ID and requested switches in runtime.log.

The matrix shader CS_MatMulAlignedOperation_5ccdaacf_Wrapped (f8425d3c03df62a0) appeared in 22 of the 44 warm top lists at 0.668 ms per frame when reported. Missing reports cannot be treated as zero. V_MATRIX uses bit 13 before exponent rebiasing, an unsigned minimum instead of the overflow select and a shift/mask for the literal permutation 0x03020706. Other selectors retain normal lowering. The short round-to-nearest arm only is affected by the rounding change. No matrix dimensions, precision or memory operations were intentionally changed.

On the uploaded shader DXIL went from 50712 to 48984 bytes and 6801 to 6269 SSA definitions. All 208 bias subtractions disappeared. All 288 half-to-float conversions and both barriers remain. tools/genesis_v_matrix_test.cpp compared every binary32 input in the changed normal arm and checked zero and every one-bit input for byte routing. Both shader variants passed DXV. Switching probe and matrix separately and together produced the expected identical bytes outside the selected programs. Static SSA liveness peaked at 177 for both screen-probe versions and 106 for both matrix versions. These estimates cannot establish physical register pressure or runtime speed. Inspect motion, temporal artifacts, flicker, reflections and scene transitions.

## Screen-probe trial

The five exported containers matched their manifest hashes. The formerly anonymous compute pass is CS_ScreenProbes_ActivateRays_d60186e6_Wrapped (39f0e9aeb156a61c). It averaged 1.365 ms per frame in the profiled Genesis IV scene. No game shaders are checked into this branch.

Run V_BASELINE.cmd and V_PROBE.cmd in separate launcher sessions, warming the same save and route each time. Use the same stock shadow file in both. V_PROBE enables only the probe option, V_NEW remains the two Alpha 2 experiments, and V_ALL includes probe. Keep REZ_SHADER_OPT unset. An existing replacement for 39f0e9aeb156a61c.compute.dxil would override the translator. Check that the probe run logged probe=true and compare the compute timing, native frame time, lighting in motion and frame spikes. V_BASELINE or a normal launch disables this trial.

At translation time, identical 32-bit integer products in at least three places move to a shared dominating block. The pass is gated by program hash, Genesis V feature, Radeon path excluding RDNA 2 and RX 9000, reuse optimization and requested switch. The effective optimization mask is part of both translation and pipeline cache identities. Switching can require fresh warmup. With just probe enabled the other four exported shaders were unchanged byte for byte.

Offline Radeon translation used wave maximum 64, view limit 999999 and title limit 606782. Both versions of all five shaders passed DXV. The target remained Wave32 with 32 threads per group. DXIL changed from 104996 to 101976 bytes, SSA definitions from 10368 to 9803, and 32-bit integer multiplies from 903 to 338. Use tools/genesis_v_probe_compare.py with two DXC dumpbin listings to compare expanded product expressions and control flow after contracting forwarding blocks. All 12705 normalized rows matched. The register-only subset changed from 866 to 301. Actual executed work may differ with branches, driver scheduling and register pressure. No hardware speedup is established.

Other programs retained are shadow-mask generation (5cf00dc39042edaf), a standard PBR pixel program (48e74d16cbfa45e3) and textured eight (b37565055f2f7d3b). Preserve their existing paths pending evidence.

## Quick test

1. Close the game and launcher. Copy the working Genesis IV or Alpha 1 launcher folder. No game data needs copying.
2. Extract the inner REZ-Genesis-V-Alpha-2.2.zip into the copy at versions/v2.4.0-complete.1 beside rez-engine.exe. Merge shader-replace-amd and retain its existing files. Confirm ReZ-Launcher.exe is two folders above the scripts.
3. Run V_BASELINE.cmd and choose Play. Warm the same save and route. Record at least 90 seconds parked and 90 driving. Close the game and launcher. Repeat with V_HOT.cmd, then reverse order. V_NEW.cmd is separate and isolates only the queue and geometry work. The scripts turn on REZ_CARD_TIMES and use the normal launcher.
4. Check rez-genesis-v-alpha-2.2 and Genesis V alpha 2.2 requested in the log. Match graphics, resolution, XeSS or FSR settings, FG and route. Compare rendered FPS, long frames, structure timings, copy gaps, shadows, reflections, roads and memory use. Repeat without timing overhead before promoting. To roll back, close both and open your untouched launcher.

## What changed

REZ_GENESIS_V accepts comma-separated names. The script name after V_ corresponds to the lowercase option. V_BASELINE clears the variable. V_ALPHA1 runs the four earlier options in this engine. V_ALL includes all eight. Existing environment overrides still apply.

| Script | Scope | How to read the result |
| --- | --- | --- |
| V_COPY2 | Includes the earlier covered-fence check and avoids atomic exchanges when no copy signal is pending under the submission lock. Every required queue dependency remains. | During profiling, the host samples the copy fence before the queue clock. cleared_ms is a lower bound on copy-tagged gap time after observed completion. unresolved_ms also includes missing samples. It cannot prove stall duration. after_present_ms overlaps tagged_ms. |
| V_RT2 | Each decoder retains up to eight source-address and full-constant matches within one private output pass. Prebuild sizing borrows geometry until it needs a placeholder. | rt_decode_reuse counts additional decoder dispatches avoided. Builds, refits, output offsets and barriers remain. Matching destination addresses across builds are insufficient evidence of unchanged inputs. |
| V_NEW | Enables copy2 and rt2 together. | Split into individual tests if either frame times or visual results change. |

## Shader investigation

Close the game. Run ShaderTools/EXPORT_HOT_SHADERS.cmd from an extracted writable folder. It checks the launcher's saved cache, the default local cache and a sibling rez-cache. If needed, drag the correct rez-cache folder onto that CMD. It must contain pipelines/created-shaders.bin. The local ZIP contains up to five selected shaders and a manifest. Look for 39f0e9aeb156a61c.dxbc. Missing shader metadata is tolerated. No automatic upload occurs.

The profiled engine logs the target's resource usage, memory access, stores, LDS meetings, replacement state and dispatch information when seen. The exporter only reads existing journals.

## Inherited Alpha 1 trials


| Script | Experiment | What to verify |
| --- | --- | --- |
| V_COPY | copy caches the highest ordered fence per queue after completion or successful wait insertion | Saves mutex work on covered copies. No GPU wait removed. copy_waits counts submissions, not stall duration. |
| V_SHADOW | shadow selects an extra Wave32 variant for 191ecaed66eea3b1 | Broadcast uniform tile data and combine positive writers only for waves targeting a single logical word. Preserve three barriers. Watch moving cascades. |
| V_CACHE | cache tapers the retained mip ceiling from 86 to 90 percent of budget | Existing recent holds and hard guard stay active. Watch for reuploads and driving hitches. taper_calls counts pressure opportunities, not bytes freed. |
| V_RT | rt retains guest build preferences instead of forcing fast trace on top-level structures | REZ_RT_FAST_TRACE takes priority. Compare total GPU cost including traversal. Builds remain intact. Adjacent duplicate destinations within a batch do not prove identical inputs. |

When profiling, direct and indirect dispatches for 39f0e9aeb156a61c log pipeline and group information. Indirect group counts stay on the GPU. The shader body is absent from this checkout. After closing the game, ShaderTools/EXPORT_HOT_SHADERS.cmd optionally reads the existing cache and writes a local ZIP for further analysis. It performs no upload. No rewrite is claimed for this pass.

## Evidence from December 20

Genesis IV at 2560x1440 XeSS Native AA with 2x FG averaged 30.40 rendered and 60.82 displayed FPS over 45 intervals. Across 6,802 timed frames, graphics averaged 29.54 ms. Gaps averaged 3.31 ms, including 2.54 ms behind copy waits. The 2.55 ms after present copy overlaps that classification. Neither measurement establishes time recoverable by removing waits. Shadow cost 1.825 ms, unidentified compute 1.365 ms, acceleration structures 0.822 ms. The guard triggered at 11,825 of 12,911 MB during loading.

Local verification includes Windows-target Rust type checking with a build-script-free harness, DXC and DXV for the candidate and 1,024 simulated exchange layouts. DXIL grew from 173,548 to 173,788 bytes. Measure on hardware. See the Genesis V workflow for native Windows tests and packaging.

## Previous Alpha 1 Windows package

[Build and tests](https://github.com/NeNoModz/ReZ/actions/runs/50635434544) at `f86cbc7ecda25a587e6d0be6b6b333689309a85afd1900bfa54c0452fe8bb190` passed the selected Windows suites with 309 passed, six ignored and zero failures. Linux validated the shader. The [Actions download](https://github.com/NeNoModz/ReZ/actions/runs/50635434544/artifacts/17370805303) expires January 3, 2027. The inner REZ-Genesis-V-Alpha-1.zip has SHA-256 `9a1b12b39b70b0d4a0ac5d8c158ad8a02bd577149b001cea4807f4b47e1a424e`. The 76 inherited shader paths and engine hash were checked before packaging. The archive also includes the optional shadow variant. Hardware testing remains open.

## Evaluating the shader and pipeline hypothesis

Reproduce the warmed IV window with `python tools/genesis_v_profile.py runtime.log --start 2026-12-20T13:42:05`. For paired runs give both files followed by two respective --start and --end timestamps in UTC without Z. Match save, camera, traffic, route, output resolution, upscaling, cache warmth and FG. Counts under sampled_frames show when an entry fell off the heaviest-pass list. These summaries cannot compute 1% lows. Use native frame captures for those.

The IV render-phase checkpoint reported 12,775 shader cache hits, zero misses and 73,967 pipelines loaded with blobs. All 44 gameplay summaries reported zero drops per frame attributed to missing pipelines at logged precision. Wait-on-compile can hide a stall without a drop. No per-frame compilation events in this capture establish its cost. The copy-tagged gaps attributable to the late-submission category averaged about 0.0015 ms per frame across reports. Most submissions in this group were queued well ahead of time. Prioritize GPU execution and queue dependencies for sustained FPS.

Matching 44 host, preparation, card and submission reports by timestamp (maximum offset 2.2 ms), group by whether the maximum native present interval exceeded 50 ms. Values below are unweighted means of the per-report averages in ms per frame.

| Metric | Five windows with a hitch | Other 39 |
| --- | ---: | ---: |
| Graphics queue | 30.80 | 29.49 |
| CPU preparation | 3.12 | 1.97 |
| Structure builds | 1.21 | 0.79 |
| Shadow | 2.02 | 1.80 |
| Compute 39f0 | 1.37 | 1.37 |
| Gaps between lists | 3.46 | 3.30 |

Scene complexity may drive multiple counters. No timing rows should be added together. Trace per-frame PSO creation and wait durations, GPU timestamps on both sides of queue waits and individual build inputs before considering any skip. The active IV shadow in the supplied log was 173,456 bytes. The separate Linux rebuild numbers above compare like-for-like compiler settings, not a byte-identical copy of that installed shader.

## Original planning notes

These historical proposals predate the profile. The scope above supersedes the proposed alpha schedule.

## Starting point

- [Genesis IV handoff](GENESIS_IV_HANDOFF.md) and [successful Windows build](https://github.com/NeNoModz/ReZ/actions/runs/50604248833) at `1db5e9f9e780323c04d7063618d378ea607e9ed398d8e28d67ccbdca9f7147a1`. Shader validation, renderer replay, translator tests, engine verification and test archive upload passed. Hardware results remain open.
- [Genesis III handoff](GENESIS_III_HANDOFF.md) and [workflow](https://github.com/NeNoModz/ReZ/actions/runs/50601414340). Keep Genesis II Alpha 2 as the owner-tested reference. The owner reported better heavy-scene performance and one small driving hitch on Alpha 2. No controlled comparison across all three builds is recorded here.
- For development, branch from the pinned IV commit into a separate experimental branch. Carry this document forward. Preserve previous builds. Iron Man remains paused.

## Acceptance criteria

Require repeatably higher native FPS and equal or better 1% and 0.1% lows, with no visual or stability regressions. Preserve resolution, texture quality, draw distance, lighting, shadows, reflections, ray counts and tracing distances. Keep the launcher, XeSS, FSR, frame generation and RDNA 2 compatibility. Target RDNA 3 first. Keep unproven changes experimental.

## Evidence so far

- **III** improved descriptor tracking, command decoding, worker scheduling, synchronization, barrier batching, texture layouts, memory allocation and cache locking. Its Wave32 shader comparisons against Alpha 2 showed 994 fewer intermediate definitions, 108 fewer ballots and 58 fewer first-bit searches.
- **IV shader translator** passed 13,668 integer-shift comparisons. One example fell from 11 to 7 intermediate instructions. Physical register pressure and occupancy still need profiling.
- **IV ray tracing** matched 3,145,728 simulated lookups. At 4,095 mixed keys, mean modeled reads were 13.94 sorted, 2.99 packed and 2.46 split. Repacking 65,536 entries cost about 0.92 ms locally. Measure rebuild frequency before expanding reuse. This optimization addresses instance lookup only.
- **IV submission** reduced a 64-job near-FIFO simulation from 2,282 to 853 ns. Promotion alone slowed from 768 to 804 ns for FIFO and 1,980 to 2,022 ns in reverse order. Existing parallel workers remain in use.

These figures measure specific operations. Native FPS gains remain unknown. The owner's 98–100% GPU utilization makes GPU profiling a priority but does not identify the bottleneck.

## Proposed hybrid work in order

| Priority | Work | Main risk and required check |
| --- | --- | --- |
| 1 | Profile expensive shaders, simplify instruction lowering and tune RDNA 3 wave execution in crates/rez-shader | Compare outputs against the old translator, validate DXIL and measure spills, occupancy and GPU time. Check RDNA 2 separately. |
| 2 | Improve resource state tracking, descriptor reuse and pipeline cache keys | Test mutable bindings, aliasing, invalidation and cold starts for stale textures or shaders. |
| 3 | Optimize ray-tracing build planning in crates/rez-gpu/src/rt.rs | Count redundant builds first. Reuse only with proven unchanged inputs and valid lifetimes. Force rebuild on uncertainty. Check moving geometry, reflections and shadows. |
| 4 | Improve parallel preparation in list/thin.rs and submission ordering | Replay FIFO, shuffled and reverse queues, timeouts and duplicates. Stress races and verify exact dependency order. |
| 5 | Reduce transfers and VRAM fragmentation, tune residency and streaming | Track peak memory, eviction and fences. Test rapid driving for pop-in and long frames. Add predictive streaming only after measuring demand. |
| 6 | Refine barriers and graphics, compute and copy queue scheduling | Isolate async overlap. Verify dependencies, wait order and resource ownership. Stress for hangs, device removal, corruption and contention. |

Defer a full render graph, scheduler replacement, new compiler IR and Vulkan backend. Revisit only if profiling identifies a limitation that incremental changes cannot solve.

## Test and rollback procedure

1. Record build hash, driver, GPU, settings and cache state. Use a fixed indoor camera, a heavy outdoor scene and the same high-speed route. Capture repeated alternating IV and candidate runs after warm-up. Keep cold-cache tests separate.
2. Measure native rendering with frame generation and upscaling off at identical resolution and cap settings. Record FPS, lows, CPU/GPU frame times, hitch counts, peak VRAM and paired captures. Repeat with XeSS, FSR and frame generation for compatibility. Compare against Alpha 2 before promotion.
3. Mirror [IV CI](../.github/workflows/genesis-iv.yml) on the development branch. Run baseline checks, differential replay, shader compiler and validator checks, Windows WARP and package verification. Test each switch independently and in combination. Record failures and run links here.
4. Reject gains within run-to-run noise. Isolate any regression by disabling one experiment at a time. Keep a separate IV folder and restore it through the existing launcher. IV's existing REZ_G4_DISABLE accepts shader, rt, commands or all. Restart after changes. Clear the variable for normal IV defaults. Genesis V switches have yet to be implemented.

## Genesis V Alpha 1 · Same-day plan

**Planning update, December 20, 2026.** Aim for a downloadable experimental build in one active development session. Start from the pinned Genesis IV revision above on a separate branch. Keep IV available in its own folder. The first milestone is one reversible GPU optimization that passes comparison tests. A package can be ready for testing before anyone has confirmed playability or higher native FPS.

### Seven concurrent agents, including the lead

Start together on the GPU bottleneck. Each specialist examines a different part of the same scene or shader workload. After the first review, select one candidate by measured GPU cost, confidence in equivalent output and ease of rollback. Split implementation, independent review and packaging among the same seven agents. Leave the game's worker count unchanged.

| Agent | Suggested effort | First assignment |
| --- | --- | --- |
| 1. Integration lead | Very High | Pin IV, define the comparison scenes, choose the candidate and own shared files, switches and integration. |
| 2. Shader translator | High | Compare one lowering change with IV using exact output tests. |
| 3. RDNA 3 specialist | High | Check wave execution, register pressure, spills and occupancy on the RX 7800 XT where measurements are available. |
| 4. Ray tracing | High | Inspect expensive lookups and redundant work. Admit a change only if it preserves geometry, ray counts, distances and results. |
| 5. GPU instruction reduction | High | Inspect compiled shaders for redundant operations and quantify the change against IV. Coordinate source edits with agent 2. |
| 6. Independent validation | High | Reproduce comparisons, test each switch off and on, and flag image, pacing or stability regressions. |
| 7. Build and compatibility | Medium | Prepare Windows CI, verify the archive and rollback path, and check the existing launcher, XeSS, FSR and frame generation. |

### Time budget and decision points

| Phase | Estimate | Exit condition |
| --- | --- | --- |
| Parallel investigation | 30–60 min | Rank candidates against the IV baseline. If captures are unavailable, label the selection provisional. |
| Implementation | 1–2 hours | Isolate the strongest candidate behind a switch with an IV fallback. |
| Validation | 30–60 min | Pass differential checks, DXIL validation and relevant replay and WARP tests. |
| Windows build and packaging | 20–45 min | Verify the executable, shader set, hashes and side-by-side installation. |
| Initial gameplay check | 30–60 min | Launch, load a save, test the heavy scene and driving route, and confirm rollback. Record hardware and settings. |

Allow **roughly 3–6 hours** if work overlaps, CI is available and hardware testing can start immediately. The upper estimates total 6 hours 45 minutes if run sequentially. Build failures or missing captures can extend the schedule. If no candidate passes, retain IV and document the failed comparisons. If hardware is unavailable, label the artifact **untested in game**. Apply the acceptance criteria above before promoting any change.

### Broader alpha and follow-up work

The **3–5 day alternative** allows more time before the first playable alpha for broader translator and shader coverage, ray-tracing build planning, descriptor invalidation, parallel preparation, VRAM fragmentation, queue coordination and interaction testing. Under the same-day plan, keep IV's implementations in those areas unless selected for the first experiment. Move remaining candidates to Alpha 2 and Alpha 3 in measured priority order.

Use seven concurrent agents for either plan. Rotate up to three additional specialists through available slots after the GPU investigation. The larger role map below describes responsibilities across phases. The estimates assume active development sessions and regular hardware feedback. Allow roughly 1–3 weeks for wider integration and 3–7 weeks for tuning, subject to profiling and regression results.

**Next checkpoint** — record the IV baseline or mark it missing, identify the candidate and log its owner, commit, switch, test evidence, CI link, hardware status and rollback steps here.

## Extended role map for 8 to 10 AI workers

Count the integration lead as worker 1. These roles describe the development team. Leave the renderer's runtime thread count unchanged. Use Very High reasoning for the lead and High for specialists where available.

| Worker | Responsibility | First deliverable |
| --- | --- | --- |
| 1 | Architecture and integration | Pin IV, assign files, define switches and own shared manifests, CI and the integration branch. |
| 2 | Shader compiler and RDNA | Select a hot shader from captures and compare one lowering change against IV with exact output tests. |
| 3 | Ray tracing | Count acceleration structure rebuilds and test invalidation for moving geometry and reused addresses. |
| 4 | Resource tracking and caches | Replay descriptor mutations, aliasing and cache invalidation before introducing reuse. |
| 5 | Parallel command preparation | Reproduce the IV queue regressions and verify ordering, duplicate handling and timeout behavior. |
| 6 | VRAM and streaming | Measure residency, eviction and transfer spikes on the driving route. Test safe lifetime boundaries. |
| 7 | Synchronization and scheduling | Map queue dependencies and replay barrier and fence sequences before changing overlap. |
| 8 | Independent review and validation | Maintain the IV comparison harness, reproduce failures and assess visual, performance and compatibility results. Keep production changes with their authors. |
| 9 | Optional performance specialist | Take profiling and benchmark analysis from 8. Rank GPU passes, report run-to-run variance and separate native frames from generated frames. |
| 10 | Optional compatibility specialist | Take RDNA 2, XeSS, FSR, frame generation and paired image checks from 8. Report unavailable hardware as untested. |

**With eight**, worker 8 covers the full test matrix and the lead schedules one candidate at a time. **With nine**, worker 9 runs comparisons while 8 reviews correctness. **With ten**, worker 10 also checks compatibility while 8 concentrates on independent replay and failure analysis.

### Execution order

1. **Establish the baseline.** Worker 1 creates a branch per experiment from the same pinned IV revision. Workers 2–7 prepare isolated tests and counters while the validation team collects baseline results. Assign one editor per shared file. Route interface changes through 1.
2. **Select the first alpha.** Rank opportunities by measured frame cost. Start with one reversible change. Other workers can continue testing on their branches. Without hardware captures, label results provisional and limit claims to the measured workload.
3. **Review dependencies.** Workers 3 and 6 check memory lifetimes together. Workers 5 and 7 verify submission order and waits. Workers 2 and 4 verify shader cache keys. Worker 8 independently reviews each candidate before integration.
4. **Integrate serially.** Worker 1 tests each switch off and on against IV, then tests interacting pairs and the combined build. Isolate any regression by reverting the last addition and repeating the failing case. Keep risky reuse and async scheduling disabled until independently validated.
5. **Hand off evidence.** For every candidate record owner, commit, switch, test commands, CI link, hardware, captures, timing range, failures and rollback. Apply the acceptance criteria above. Extra workers can expand test coverage but cannot replace hardware runs.
