# Wide source audit: duplicate hashing and probe histograms

Branch: `perf/rez-wide-source-audit`. Two Astra agents audited CPU/memory and GPU/shader work independently. This branch includes the earlier audit fixes and experiments.

## Initial memory hash work

The card shadow upload path records exact dirty byte copies and then hashes each affected 64 KiB piece. Before this change, it dispatched once per exact byte range, even when several ranges named the same piece. A sparse upload can therefore hash one unchanged-after-upload piece hundreds of times. The after-list comparison path already coalesces piece coverage; the initial hash path did not.

The new iterator unions ordered overlapping or touching hash-piece spans per shadow and dispatches each covered piece once. It preserves exact byte uploads, holes between uncovered pieces, skew, the full-initialization path and dispatch bounds. No copy range is broadened and no required page hash is skipped. Integer hash math and the original compare shader remain unchanged. This is an engine source change; the shader overlay alone does not apply it.

For 512 isolated dirty bytes within one aligned 64 KiB piece, scheduled initial hashing becomes one dispatch and one piece instead of 512 dispatches and 512 pieces. That changes logical source hashing from 32 MiB to 64 KiB for that constructed sparse case. It does not establish how often the pattern occurs in the game or how much frame time it consumes. Dense uploads already covering each piece once are controls, with no piece-read reduction expected.

## Ray-tracing probe histogram overlay

Four AMD ScreenProbes trace shaders complete their rays and pixel writes, then count matching uint keys. Their original tail selects each distinct key across a 64-thread group using a synchronized loop: two setup group barriers and ten barriers per selected key, including the invalid sentinel when present. Its only externally used result is an unsigned atomic addition to the key's histogram bin; the previous atomic value is unused.

The candidate replaces only that tail with exact-key `WaveMatch` counting within the existing 32-lane waves. One lane per distinct valid key in each wave adds that wave's count to the same clamped histogram address. The sentinel remains 65,535; full-width keys, uint multiplication/addition wrap and the original address clamps remain. A key in both halves may require two atomics instead of one. The final histogram adds are equivalent modulo 2^32, while whole-group synchronization in this tail is removed. More atomics can offset some benefit; actual GPU timing is required.

The source before the histogram tail, ray queries, candidate handling, image writes, lane assignment, WaveSize and resource layout are retained byte-for-byte. This experiment leaves the main installed shader pack unchanged. The tool compiles reference and candidate production shaders, including the applicable `rt-uncapped` variants, and checks source invariants and exact-key models. WARP executes candidate tail fixtures against independent GPU per-lane atomic and CPU references; the report states the actual WARP wave width and whether literal legacy tails also ran. Software GPU output matching is not RX 7800 XT timing or whole-game visual parity.

## Trial use

Download and extract the `REZ-probe-histogram-trial` artifact. Keep `TRY_PROBE_BINS.ps1` beside the `reference` and `probes` folders. With the game closed, run one of:

```powershell
.\TRY_PROBE_BINS.ps1 -Root 'C:\Games\REZ' -Mode reference
.\TRY_PROBE_BINS.ps1 -Root 'C:\Games\REZ' -Mode probes
```

The helper copies the installed AMD pack into a unique trial folder, applies the four-program overlay and launches `PLAY.cmd` with `REZ_SHADER_REPLACE`, restoring the caller's environment afterward. Use a short ASCII package path. The shader trial needs a compatible existing REZ AMD package; it does not replace the engine or launcher. Compare equally warmed settings and the same stationary/driving route, measuring native FPS and frame time. Graphics settings, pacing, resolution, XeSS and FSR are not altered by either change.

## Verification

The Windows workflow runs pure range-coverage tests, actual initial-hash and post-edit comparison shaders on WARP, full renderer library tests and diagnostics compilation. A separate job compiles both production shader variants and executes the histogram fixtures. Mandatory success markers are required, so missing shader execution cannot count as validation. Raw results are uploaded with the trial and engine proof artifacts. Any native FPS gain remains unmeasured until tested on the target machine.

## Reviewed core source

Only the initial-hash recording loop in `host.rs` changes here. Its pinned baseline entry explicitly documents the optimization while retaining earlier reviewed work. New planner and WARP tests cover piece coverage and hash/flag equality; shader experiments are generated in a separate overlay rather than modifying pinned replacements.
