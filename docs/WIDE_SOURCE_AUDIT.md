# Wide source audit: duplicate hashing and probe histograms

Branch: `perf/rez-wide-source-audit`. Two Astra agents audited CPU/memory and GPU/shader work independently. This branch includes the earlier audit fixes and experiments.

## Initial memory hash work

The card shadow upload path records exact dirty byte copies and then hashes each affected 64 KiB piece. Before this change, it dispatched once per exact byte range, even when several ranges named the same piece. A sparse upload can therefore hash one unchanged-after-upload piece hundreds of times. The after-list comparison path already coalesces piece coverage; the initial hash path did not.

The new iterator unions ordered overlapping or touching hash-piece spans per shadow and dispatches each covered piece once. It preserves exact byte uploads, holes between uncovered pieces, skew, the full-initialization path and dispatch bounds. No copy range is broadened and no required page hash is skipped. Integer hash math and the original compare shader remain unchanged. This is an engine source change; the shader overlay alone does not apply it.

For 512 isolated dirty bytes within one aligned 64 KiB piece, scheduled initial hashing becomes one dispatch and one piece instead of 512 dispatches and 512 pieces. That changes logical source hashing from 32 MiB to 64 KiB for that constructed sparse case. It does not establish how often the pattern occurs in the game or how much frame time it consumes. Dense uploads already covering each piece once are controls, with no piece-read reduction expected.

## Ray-tracing probe histogram overlay

Four AMD ScreenProbes trace shaders complete their rays and pixel writes, then count matching uint keys. Their original tail selects each distinct key across a 64-thread group using a synchronized loop: two setup group barriers and ten barriers per selected key, including the invalid sentinel when present. Its only externally used result is an unsigned atomic addition to the key's histogram bin; the previous atomic value is unused.

The candidate replaces only that tail with exact-key `WaveMatch` counting within the existing 32-lane waves. The sentinel check runs before WaveMatch: validity depends only on the key, so excluding sentinel lanes cannot change a valid key's peer count. One lane per distinct valid key in each wave adds that wave's count to the same clamped histogram address. The sentinel remains 65,535; full-width keys, uint multiplication/addition wrap and the original address clamps remain. A key in both halves may require two atomics instead of one. The final histogram adds are equivalent modulo 2^32, while whole-group synchronization in this tail is removed. More atomics can offset some benefit; actual GPU timing is required.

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

## Recorded validation

The engine source at `d7c9e2ddcda51c4b186a00bf797abc933af2997870f512918c6429f4f2e498b9` passed the [Windows engine job](https://github.com/NeNoModz/ReZ/actions/runs/50292575314), with [raw engine evidence](https://github.com/NeNoModz/ReZ/actions/runs/50292575314/artifacts/17225067233):

- 1,004 renderer tests passed, 0 failed, 38 existing GPU/manual tests ignored.
- Three standalone planner tests passed, including 20,000 randomized dirty-range fixtures.
- Mandatory actual hash shader execution passed all five skews, with 30 reference hash dispatches versus 10 coalesced, identical hash words, preserved untouched gaps, and correct clean/mutated compare flags.
- Sparse model: 512 hash dispatches and 32 MiB logical source hashing became one dispatch and 64 KiB. Dense and separated-page controls retained all required page reads.
- Earlier fused-copy and packed-instance output tests and diagnostics compilation passed again.

The final shader tool at `ca62a66b2ec2c18f5600b3432356f954adc174457125dbb9405959093a645e3b` passed [shader validation](https://github.com/NeNoModz/ReZ/actions/runs/50302251469), with [full compiler proof](https://github.com/NeNoModz/ReZ/actions/runs/50302251469/artifacts/17229047671) and the complete [REZ-probe-histogram-trial.zip](https://github.com/NeNoModz/ReZ/actions/runs/50302251469/artifacts/17228844346) (422,461 bytes):

- All eight reference/candidate production pairs compiled and validated. Each dropped from 13 static DXIL group-barrier calls to one, retaining one prefix barrier. Ray-query flags, allocation/query counts, atomic call-site count and image buffer-store counts matched each reference. Each candidate contains one WaveMatch operation.
- The full-width key/address model matched 131,456 synthetic keys across 2,054 groups. Modeled atomic additions increased from 59,313 to 81,729 because a shared key can be counted separately by each Wave32 half. These counts are not measured GPU transactions or execution times.
- WARP advertised native wave width 4. Eight extracted candidate runs and four independent per-lane GPU reference runs passed against the C++ oracle, with 128 groups per run. Valid/sentinel mixtures, duplicate keys, uint count wrap, shift overflow and clamped address aliases matched. Two address-edge tests fold only the final address to keep allocations small; the other two use untouched production address expressions.
- The production Wave32 shaders compiled, but the literal two-wave legacy tail could not execute on this Wave4 WARP device. Wave32 output/performance on RDNA 3 and whole-game visuals remain unverified. The mandatory portable candidate body executed rather than skipping output validation.

An initial shader check assumed one intrinsic call by name. Inspecting the emitted DXIL showed a second, unused WaveMatch on the sentinel branch. The tool now counts official DXIL opcode 165 and the candidate explicitly excludes invalid keys before matching, eliminating that redundant call. Only the successful final trial linked above is complete; an earlier failed run's partial artifact is not a usable trial pack. Engine code did not change during shader-only revalidation.

Duplicate initial hashing is automatically removed in builds from this branch. The two earlier environment-controlled experiments remain opt-in; the histogram overlay remains a separate opt-in trial and is not yet a launcher experimental-tab switch. Updating source does not update an already installed engine. None of these validations establish a native FPS gain on an RX 7800 XT.
