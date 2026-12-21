# Phase 2 — validated compiler architecture prototype

## Decision

Advance the cold-translation architecture to a standalone experimental integration candidate. Do not claim a sustained native FPS gain or promote to the supported renderer. The separate integer conversion guard pass has concrete generic RDNA 3 ISA evidence but still needs actual GPU tests. This directory contains research patches, not changes to the production translator. Apply on a disposable worktree only.

## Latest baseline and inputs

The current Alpha 2.2 shader changes since Alpha 1 were retrieved from the experimental proof branch. Git blob hashes verified for Cargo.toml, emit/bitcode/opt.rs, emit/lower.rs, emit/mod.rs (SHA-256 object hashes) and emit/alike.rs (SHA-1 object hash). Other translator files came from the earlier local Alpha 2 workspace; compare against current branch before integrating. Harness uses genesis-v, AMD true, RDNA2 false, wave max 64, AMD loops enabled outside Wine. Host view-limit defaults; private shader exports never uploaded. The five shaders are those listed in the preceding proof README.

## CPU control-flow architecture

Original analysis 39f0: 13,890 graph blocks, 9,997 branch regions, 21 ultimately divergent. Changes:
- Dense eager branch membership replaced by packed, on-demand region walks with an immutable CFG/postdominator plan.
- Incremental union of newly divergent regions; monotone wave-uniform facts removed within each sweep.
- Join reachability first walks backward and then prunes forward to the backward set.
- Legacy branch-region wrapper returns the original boolean membership for other callers. The recorded region membership and order match the original solver, and only divergent regions are retained in Alike. Branches_around already skips uniform branches.

Monotonicity: all evolving facts only lose truth; predicates consult positive facts. Early removals therefore converge to the same greatest fixed point. Immutable graph traversal is unchanged; pruning the forward search retains the old intersection. Test coverage:
- Actual reference solver checked same, together, left_together, all and filtered region memberships for the invoked analysis in both baseline and Hot modes (two checks each).
- 24,000 randomized graphs compared exact old/new region membership and order, union, lazy retrieval, loops, indirect exits/wide flags.
- Independent reverse-first reachability comparison on 25,782 random graph queries.
- Five exported shaders, both baseline and Hot: byte-identical DXIL; DXV all pass. Four alternating timing pairs per mode, all outputs compared byte-for-byte, no game process/GPU.

| Shader/mode | Median before | Median after | Reduction |
|---|---:|---:|---:|
| 39f0 baseline | 2.5604 s | 1.3865 s | 45.85% |
| 39f0 Hot | 2.6572 s | 1.3728 s | 48.34% |

See cold-bench.json for every measured sample and other shaders. Smaller translations have mixed results (f842 roughly 2 ms slower in Hot); do not generalize percentages to all shader compilation. Memory allocated for 39f0 branch-membership payload falls from 138,858,330 bytes (9997 × 13890 booleans) to 36,624 bytes (21 × 218 × 8 bytes), excluding shared postdominator table, CFG, vector overhead and temporary allocations. No claim about total memory/VRAM. Timing binaries included light profiling; clean release harness also builds and validates.

## GPU candidate

See GPU-RESULT.md. Intguard bit 21 is explicit, independent of hot/all, Radeon path excluding RDNA2 under the same Genesis gate; strict float restrictions. The pass changes only direct integer cast consumers of a matched legacy zero guard, with exact conservative normal constant scale bound. 38 sites, 73 fewer SSA definitions, 35 fewer comparisons and 38 selects, 20/20 DXV validations, 10/10 canonical main-body comparisons, 301,989,888 boundary cases, filtered structural Rust unit test. LLVM gfx1101 isolated generic native ISA 14→12 instructions and one less used VGPR. This is not the Windows D3D12 driver or the full game's shader ISA; actual FPS unmeasured.

**Composition check:** clean uninstrumented release harness with both changes compiled. All five shaders in each of baseline, Hot, intguard, Hot+intguard (strict mode) are byte-identical to independent GPU specialist's corresponding outputs and validated by DXV (20/20). A benign unused clear_members helper warning remains. No installed game/launcher, image settings or cache changed.

## Reproduction

On a disposable copy of proof branch, copy crates/rez-shader and crates/rez-tracy into an isolated folder under crates/. Copy Cargo.lock, Cargo.toml.example as Cargo.toml and main.rs.example as src/main.rs. Build release offline with matching pinned tools. Save baseline executable and its outputs. Apply lazy-regions.patch then lazy-alike.patch with patch -p1 from the harness root; apply intguard-opt.patch and intguard-switch.patch optionally. Rebuild. Set REZ_GENESIS_V to empty or hot to compare CPU analysis with candidate disabled; set REZ_GENESIS_V=intguard or hot,intguard with REZ_AMD_STRICT_FP=1 for GPU candidate. Store private exported .dxbc files locally only. The harness names output .dxbc.dxil beside input; compare SHA/bytes and run DXV on all outputs. The benchmark script expects latest-baseline and candidate named executables plus latest-baseline-output/{off,hot} with the reference containers. Use rustc --edition=2024 -O lazy-regions-proof.rs -o regions-proof; run regions-proof. Compile check_guard.c with strict standard floating point behavior (e.g. cc -O2 -fno-fast-math check_guard.c -o check_guard). isa_guard.py uses LLVM 19's AMDGPU backend. compare_corpus.py expects baseline/candidate and baseline-hot/candidate-hot folders containing DXC dumpbin listings as .asm files. Review paths in scripts before running.

## Interpretation and hardware gates

The 46–48% gain is offline CPU translation of one uncached hot shader. It matters at launch/cache rebuild or if a shader gets translated midgame, but cached shaders do not translate every frame. The GPU pass is the direct sustained-FPS hypothesis. Neither the actual D3D12 driver machine code nor GPU time has been measured; instruction reductions are not frame-time claims. No full rewrite or FPS guarantee. Prioritize native GPU pass timings and correct output for continuing research. Keep XeSS, FSR, pacing and image fidelity intact. Use controlled warm A/B with FG off, the same save and route and graphics, compare median GPU time and native frame-time percentiles, and re-check upscaling/FG compatibility.

No raw game assets, logs, shader binaries or private user files were published.
