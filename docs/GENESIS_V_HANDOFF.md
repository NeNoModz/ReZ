# REZ Genesis V · Engineering handoff

**Status — planning only.** Genesis IV is the last verified experimental build. Start by recording a repeatable RX 7800 XT baseline. Keep the working renderer and replace individual hot paths behind independent switches. No Genesis V runtime changes or release are included here.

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

## Planning assumptions

Allow roughly 2–5 days for a first experiment, 1–3 weeks for a playable alpha and 3–7 weeks for tuning with regular hardware feedback. These are provisional engineering estimates. The earlier 5–11 month estimate covered a separate full rewrite.

Suggested staffing if available — Very High reasoning for architecture and integration, High for shader, ray-tracing, scheduling and independent review. Prioritize independent review of synchronization, reuse and memory lifetimes. Reasoning effort cannot guarantee correctness. Earlier bug percentages were subjective guesses with no measured basis. Use test evidence and hardware results for release decisions.

**Next checkpoint** — attach the IV baseline captures, identify the most expensive GPU pass and implement one reversible change with an equivalence test. Record its commit, switch, test results, timing spread and rollback instructions here.
