# Shader architecture proof gate — 2026-12-21

**Decision: no full rewrite approval yet.** Two additional small candidates were tested and neither establishes native GPU speedup. This branch is based on the current Genesis V Alpha 2.2 branch; its production renderer is unchanged. Patches in tools/shader-proof are research only. No guest shader binaries or private logs are included.

## Actual input and baseline

The owner-provided hot shader export contains five containers with identifiers 39f0e9aeb156a61c, 48e74d16cbfa45e3, 5cf00dc39042edaf, b37565055f2f7d3b and f8425d3c03df62a0. Standard DXC could not read the guest containers directly; the existing ReZ translator produced host DXIL successfully. Local source was the older Genesis V Alpha 2 workspace snapshot (local 4fa4d806822829c257f9f57ed7b820504db55602fa354b04d3647dcd61875ad3), not the current remote Alpha 2.2 engine. AMD=true, RDNA2=false, max wave=64, AMD loops enabled non-Wine, genesis-iv feature. No game process or GPU device was used. All baseline and constant-select candidate outputs validated with DXV.

## Candidate A: fold float comparisons of constant select arms

A local exact transformation for scalar f32 selects with both arms and comparison constant finite normal or signed zero, considering all 16 ordered/unordered predicates. Excludes subnormals and NaNs rather than relying on floating point mode. 32,768 modeled predicate/arm cases passed (the model is not whole-shader output proof). The offline translator built successfully. Counts below are assignment instructions plus br/store/ret in DXC listings; not native machine instructions.

| Shader | Baseline count | Candidate count | Bytes before | Bytes after |
|---|---:|---:|---:|---:|
| 39f0 | 11941 | 11929 | 104244 | 104180 |
| 48e7 | 6435 | 6435 | 56306 | 56306 |
| 5cf0 | 10904 | 10834 | 94056 | 93676 |
| b375 | 11119 | 11116 | 97816 | 97800 |
| f842 | 6844 | 6844 | 50644 | 50644 |

85 fewer counted DXIL instructions. An isolated generic compare-of-select kernel compiled using LLVM 19 AMDGPU gfx1101 and default<O3> produced identical instruction lists (7 instructions each, including endpgm); this is not the Windows DX12 driver nor the full shader. Reject as a sustained-FPS proof. Do not assume an intermediate-code reduction translates to hardware work.

## Candidate B: cache BDD support during the uniformity fixed point

Cache only the immutable support of a boolean, not the evolving facts. In four alternating runs per variant, each of the five output containers was byte-identical to its unmodified baseline. Median translation time for 39f0 was 3.004 s vs 2.758 s; other shaders showed mixed results, with significant noise. No repeatable general speedup or GPU execution improvement established. Numbers and instrumented-harness timings are in paired.json. No production inclusion.

## Translation profile

One traced 39f0 run spent 2.6539 s in translation, including 2.1338 s in lowering (1.3156 s Lower::new, 0.7801 s Lower::run), 0.1792 s building IR, 0.2918 s structurizing, and 0.1464 s writing DXIL (nested inside lowering). The compiler optimizer passes total approximately 0.15 s in a separate sample. Cold translation optimization should focus on lower construction and analysis, not blindly replace the final optimizer. This is CPU wall time, not GPU frame time. Profile build is instrumented, not a release benchmark.

## Existing stronger experiments in current remote branch

See docs/GENESIS_V_HANDOFF.md. V_PROBE already cuts 903 to 338 static integer multiplies in 39f0 with normalized expression comparison; V_MATRIX cuts 6801 to 6269 SSA definitions for f842. Both pass DXV. Prior V_HOT test had 29.02 vs baseline 28.65 native FPS in unmatched gameplay windows, so only an observation. 24,096 first-run misses in V_HOT confound cold vs warm comparisons. Existing data do not prove a full rewrite will beat Genesis V. 100% GPU utilization does not identify the expensive stage. Preserve all upscaling, pacing and visual features.

## Reproduce the local experiments

On a disposable worktree of the recorded local source, build a harness with rez-shader (genesis-iv feature), including the existing Cargo.lock. Call rez_shader::emit::set_host_amd(true), set_host_rdna2(false), set_host_max_wave(64), set_amd_loops(true,false), then translate(&bytes). Save host DXIL and elapsed CPU time. Run DXV and DXC -dumpbin for the same private inputs. Apply each patch independently, never both simultaneously, rerun counts and validations; patches are against the older source and may not apply to remote HEAD. Run python3 tools/shader-proof/isa_probe.py on a host with libLLVM-19.so. Compare baseline and candidate instruction lists, not disassembly file size. No private inputs or compiled host shaders should be uploaded to Git.

## Next acceptance gate

Use same save/camera/route and settings on RX 7800 XT, FG off for native measurements, compare alternating warmed V_BASELINE/V_PROBE/V_MATRIX runs, repeat with timing enabled for target GPU pass cost. Record GPU frame time and native frame-time percentiles; check moving shadows, lighting, reflections, streaming and frame pacing, then compatibility with XeSS and FSR. Use offline target-specific ISA/register/spill evidence if available, but actual Windows driver GPU timings decide whether to start full architecture work. Profile cache invalidation and pipeline creation separately for stutter. A 1.365 ms pass cannot deliver a massive FPS jump by itself; even eliminating it from a 32.9 ms serial frame would reach only about 31.7 FPS from 30.4, assuming no overlap and no other effects.
