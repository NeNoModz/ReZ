# Standard renderer DXIL and wave audit

**Baseline** — Twilight `3ee6ba5c` from [Windows build 52157326309](https://github.com/NeNoModz/ReZ/actions/runs/52157326309). Standard engine only. This review includes the actual shipped replacements and the runtime translator source. No shader, compiler setting, queue or preset changed. The available ZIP does not contain the user's live translated shader cache, per-pass timings or driver ISA.

## Decisions

1. **Keep current optimization levels.** Every normal replacement already targets Shader Model 6.6 at DXC `-O3`. The runtime translator writes its own DXIL. Adding an optimization flag to the HLSL build cannot optimize translated programs.
2. **Measure before editing.** The biggest AMD compute programs here trace temporal tiled shadows. Confirm the active hashes and their contribution to time on the RX 7800 XT before working on their register lifetimes. Confirm reflection ray divergence and volume barriers separately. File size, source lines and instruction counts alone cannot establish a GPU bottleneck.
3. **Preserve wave contracts.** The package contains 169 binaries pinned to Wave32, zero pinned to Wave64 and 49 with no fixed size. Removing wave annotations could change pixel ownership, ballot masks, packed work lists and temporal histories.
4. **Make future builds reproducible.** The freshness predicate in `apps/rez/build.rs` compares source/include times to output times. A changed DXC path, executable, flags or profile can rerun the build script and still leave the previous DXIL in place. Use clean build outputs for all A/B tests until this is addressed.

## Checks on the delivered files

I compared all 218 DXIL entries from `ReZ-Twilight-Drop-In.zip` with the engine artifact. All matched byte for byte. DXV validated 218/218, and DXC dumpbin reported Shader Model 6.6 throughout. Compiler metadata was `dxcoob 1.9.2602.17 (21d28f727)`. The inspection toolchain was DXC 1.10.2611.19 with its DXV. The optimization column is derived from the build rules. An artifact's shader model and wave metadata are directly observable.

| Packaged folder | DXIL | Compute / pixel / vertex / mesh | Wave32 | Inline ray query sites present in this many files | DXC |
|---|---:|---|---:|---:|---|
| shader-replace | 109 | 94 / 8 / 5 / 2 | 76 | 64 | -O3 |
| shader-replace-amd | 86 | 84 / 2 / 0 / 0 | 72 | 64 | -O3 |
| shader-replace-amd/rt-uncapped | 20 | 20 / 0 / 0 / 0 | 20 | 20 | -O3 |
| shader-replace-amd/shadow-merge | 1 | 1 / 0 / 0 / 0 | 1 | 1 | -O3 |
| Each pack's nvidia-od | 2 total | 2 / 0 / 0 / 0 | 0 | 0 | -Od |

Pack totals include mutually exclusive variants. All 109 and 86 base names matched their respective source sets exactly. The shared set also has 64 `.views` and six `.interface` files, the AMD set 64 and five. `shaders/disabled/` holds four excluded mesh shaders, including foliage replacements linked to prior corruption. Keep them excluded. The source checks in `python tools/check_amd_rt.py` passed with 242 switchable query declarations, 144 already specialized and 52 programs selected by the test. This narrower source selection differs from counting compiled containers with any inline trace.

### Programs to investigate if active and expensive

Counts below are static occurrences in the **AMD base** DXC listing. A definition is an SSA assignment, a phi merges values on different control paths, and a trace site is one static inline ray query instruction. A loop can execute a site many times. Mutually exclusive code can also contain many sites. These counts are not executed rays, VRAM traffic, VGPR allocation or a timing ranking.

| Hash under `shaders/replace-amd/` | Pass | Definitions | Phi | Raw loads | Trace sites | Investigation |
|---|---|---:|---:|---:|---:|---|
| `ffd9788ba9fec033` | HQ tiled shadow, 1/2 RPP | 39,834 | 1,376 | 2,187 | 36 | 113 ballots and 72 indexed lane reads. Inspect near, continuation and far ray state live across non-opaque hits. |
| `7ec122fc9eedf367` | HQ tiled shadow, 1/8 RPP | 39,021 | 1,239 | 1,987 | 18 | Compare time per occupied tile and actual ray count against the 1/2 variant. |
| `1250dc0656b3c091` | HQ tiled shadow | 36,792 | 1,280 | 2,042 | 36 | Check repeated alpha-tested candidate paths and long-lived descriptor handles. |
| `221925bf9ed4e06e` | HQ tiled shadow, 1/8 far only | 34,906 | 1,050 | 1,750 | 6 | Isolate dispatch volume from register cost. |
| `191ecaed66eea3b1` | Tiled cascades | 20,047 | 5,182 | 422 | 0 | 256 threads, three barrier sites, 95 sample sites. Check branch divergence and live filter state. |
| `6871d6e4b3ac9a10` | Water transmission volume | 13,430 | 667 | 494 | 0 | 19 barrier sites, also 19 in the portals-only `a10179ab7eda0dc3`. Already half-size with froxel outputs. |
| `41d9434155880e8a` | Mixed reflection trace | 4,874 | 643 | 254 | 3 | Trace divergence, selected ray bins and candidate loop lengths may dominate even with less code. |

For each actual hot PSO, use [Radeon GPU Profiler](https://gpuopen.com/rgp/) on the target system. Match the queue, event, PSO and shader hash. Record driver, shader variant, actual wave size, VGPR/SGPR allocation, LDS per group, scratch bytes or spill loads/stores, occupancy limit, active waves and duration. Inspect live-register peaks in [Radeon GPU Analyzer](https://gpuopen.com/rga/) using the same root signature and RDNA3 target where supported. Offline ISA is a hint until matched to that driver's actual PSO. Use Nsight Graphics on NVIDIA and Intel GPA on Intel for independent checks. Check cache misses and memory stalls alongside occupancy. Only pursue register-lifetime changes when the captured event is costly and the ISA confirms spills or a register-limited occupancy step. A variant with fewer registers can lose to extra loads.

## Where the code comes from

| File and entry point | Current standard behavior | Proposed action after baseline |
|---|---|---|
| `apps/rez/build.rs` — `STAGES`, `dxc`, `compile`, `replacements_in` | Uses `DXC`, newest Windows Kit or PATH. Targets cs/ps/vs/ms_6_6 with `-nologo -E main -HV 2021 -O3 -Qstrip_reflect`. AMD variants define `AMD_VARIANT_NO_CAND_CAP=1` or `AMD_VARIANT_SHADOW_TILE_MERGE=1`. | Record exact compiler build and hash compiler, included sources, entry, profile, definitions and flags per output under the build lock. Invalidate on any mismatch. Test incremental vs clean, including stale variant removal. Keep validator enabled. |
| `crates/rez-gpu/src/shader_replace.rs` — `folder`, `open`, `active`, `identity` | AMD selects its own set. Explicit `REZ_SHADER_REPLACE` overrides it. `REZ_AMD_GI_PROBES=1` can add the shared `2dc364df5d3278b8` and `940c2635dc1312f4` pair. A successful folder load alone does not establish use. | Include actual selected hash, stage, replacement/translation, variant and refusal reason in the diagnostic join. Keep heap, group-base, root binding, sampler, write footprint and fallback checks. |
| `crates/rez-gpu/src/pipeline.rs` — `translate`, `native_half`; `shader_cache.rs` — `translation` | Decodes the guest native program and derives stores and thread dimensions. Runtime translation is cached separately from active replacement identity. | Compare a cache miss and hit for identical settings. Keep guest writes, wave semantics and thread mapping. Scope each candidate to reviewed hashes first. |
| `crates/rez-shader/src/emit/mod.rs` — `translate`, `shader_opt`, `shader_passes`; `lower.rs`, `bitcode/opt.rs`, `bitcode.rs`, `shader.rs` | Native program to IR, lowering, clean-up, bitcode and SM 6.6 container. Existing passes include dead-code removal, folding, reuse, guard simplification, raw-load merging and dominated-load reuse. Default RX 7000 path removes fast float and legacy fast multiplication unless overridden. | Log effective mask and selected forms. Test narrowly shortening live ranges, e.g. materialize a pure value at its use when safe. Preserve FP mode, denormals, NaN guards, signed zero, bounds and alias rules. Do not move reads across barriers, atomics, divergent descriptors or potential writes. |
| `crates/rez-gpu/src/shader_cache.rs` and `pipeline/manifest.rs` — `translation_settings_for` in the latter | Translation identity includes wave and optimization inputs. Driver warm state separately uses translation settings and replacement identity. | Add every new behavior-affecting capability or policy to both identities where consumed. Test A→B→A with warm caches and rollback. Keep timestamps out of these keys. |
| `crates/rez-gpu/src/host.rs` — `compile`, `indirect.rs` — argument clamp, `rt.rs` — decode/positions | Separate D3DCompile helpers for plane drawing, heap scatter, argument handling and RT preparation target SM 5.1 with flags 0. This is a distinct compiler path. | Time helpers before considering an isolated FXC level-3 build or offline DXC port. Compare exact argument buffers, dispatch splits, geometry and output. Preserve Wine compatibility and a tested fallback. |
| `tools/check_amd_rt.py`, `recheck_rt_dxil.py`, `check_rt_vector_dxil.py`, `rt_probe_bins.py` | Comparative tools reuse the CS 6.6 O3 compiler recipe or inspect previous outputs. The historical compile comparison uses `git archive` of a pinned revision. | Ensure the pinned commit exists for historical comparisons. It is absent here and a depth-1 checkout cannot assume it. Run a clean same-revision control separately. Keep validation, static metrics and GPU timings in separate fields. |
| `.github/workflows/twilight.yml` and `scripts/BUILD_AMD.ps1` | The workflow calls the source-only AMD check, library tests, build and packaged GI test. `x86-64-v3` affects host CPU code. | Add a DXV and metadata matrix for the final package, check both sidecars and both AMD variants, run shader integration tests explicitly, archive compiler identity and a per-hash report. |

### Vendor-specific correctness gates

- **Adapter capability.** `crates/rez-gpu/src/host.rs` checks SM 6.6 and logs OPTIONS1 wave minimum and maximum. The emitter receives the maximum. Before future fixed-width specializations, also check WaveOps, the supported range, required model and PSO acceptance. A maximum alone is insufficient to select an arbitrary smaller width. Retain a supported translated form when legal and reject incompatible substitutions explicitly. See [OPTIONS1](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_feature_data_d3d12_options1) and [WaveSize](https://microsoft.github.io/DirectX-Specs/d3d/HLSL_SM_6_6_WaveSize.html).
- **AMD.** `emit/lower.rs` keeps required wave widths. `emit/mod.rs::translate` has a scoped Wave32 retry for unsupported translations on a Wave64-capable AMD path. AMD water shaders `6871…`, `a101…`, `926c…` specify 32 lanes and meet through shared memory. The shared versions compute the number of waves at runtime. Test all cross-wave sums, min/max, empty masks and barrier convergence before changing either. A 64-thread group does not establish Wave64. Never remove the reflection candidate guard as a performance shortcut.
- **NVIDIA.** Wave32 hosts need the translator's paired/exchange or proven independent halves for guest Wave64. Keep the `191ecaed66eea3b1` sidecar for affected native Blackwell 616–620 drivers. The shared base in this ZIP is 40,636 bytes but its header digest differs from `STRUCTURED_SHADOW`. Size alone cannot bypass this guard. The AMD copy of the sidecar is an artifact of common packaging.
- **Intel.** Preserve the Windows Intel LDS fence path in `emit/lower.rs` and test actual reported subgroup capabilities including widths below 32 where supported. Audit dynamic reductions in shared `6871…`, `926c…` and `a101…` with partial groups, and tile masks in `136986812880cead`. Avoid extrapolating NVIDIA lane behavior to Intel.
- **Ray queries.** `crates/rez-shader/src/emit/rayquery.rs`, `shaders/replace-amd/rt_geometry.hlsli` and `crates/rez-gpu/src/rt.rs` assume triangle-only host geometry for specialization. Revalidate on any change to BLAS geometry. Keep alpha-tested material selection, non-uniform descriptor access, candidate termination, committed-hit state and tile-list ownership exact.

## Reproduce and qualify changes

Run `python tools/check_amd_rt.py` and `cargo test --locked -p rez-shader -p rez-gpu` on the standard Windows build. Include integration tests such as `shadow_atlas.rs` and `fog_tile_bounds.rs`. For the following standalone Python check, run from the extracted engine directory containing the two pack folders with DXC and DXV on PATH. The output is one CSV row per shader. The parser matches the inspection version's dump format.

```python
from pathlib import Path
import csv, re, subprocess, sys
writer = csv.writer(sys.stdout)
writer.writerow(["file","model","wave","definitions","phi","raw_load","inline_trace","barrier"])
for directory in ("shader-replace", "shader-replace-amd"):
    paths = sorted(Path(directory).rglob("*.dxil"))
    assert paths, directory
    for path in paths:
        subprocess.run(["dxv", str(path)], check=True, capture_output=True)
        text = subprocess.check_output(["dxc", "-dumpbin", str(path)], text=True)
        model = re.search(r'!"([cpvm]s)", i32 6, i32 6', text)
        assert model, path
        wave = re.search(r"; WaveSize=(\d+)", text)
        calls = re.findall(r"\bcall\s+[^@\n]*@dx\.op\.(\w+)", text)
        writer.writerow([str(path), model[1] + "_6_6", wave[1] if wave else "auto",
                         len(re.findall(r"^  %[^ ]+ = ", text, re.M)), text.count(" = phi "),
                         calls.count("rawBufferLoad"), calls.count("rayQuery_TraceRayInline"),
                         calls.count("barrier")])
```

For each candidate, change one variable. Keep driver, cache warmth, RT mode, upscaler, internal and output dimensions fixed. Capture identical workloads with frame generation off first. Require unchanged descriptors, thread contract, view and interface sidecars, legal barriers and command replay for a shader-only change. Separately capture affected input/output UAVs with `crates/rez-gpu/src/passrec.rs` using `REZ_RECORD` and F8. Disable texture recording when timing. Validate integer outputs exactly, then test lighting and temporal histories across motion, disocclusion, water, foliage and cuts. CPU command replay alone cannot validate driver execution, pixels, NaNs, occupancy or timing. Keep a fallback whenever validation or visual equivalence fails.
