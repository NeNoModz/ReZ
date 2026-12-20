# Genesis III experimental handoff

Work only on `experimental/genesis-iii`. The starting point is [replay commit 3da6fd3b](https://github.com/NeNoModz/ReZ/commit/3da6fd3b624e40ee5b579164e96a9646dd5053493be9b154e2fec3787a7e0d4b). Its parent experiment used the Genesis II Alpha 2 baseline at `401bb91f`. Keep that install and its launcher untouched. No release or merge is intended.

The goal is higher native FPS on Radeon RX 7800 XT without reduced image quality, streaming, frame pacing, FSR, XeSS or frame generation. The owner usually tests at 1440p with the Series X preset and XeSS Balanced. Previous command-line launch paths lost launcher settings. Compare through the same launcher with independent copies and record settings.

[Prior Windows run](https://github.com/NeNoModz/ReZ/actions/runs/50580014249) verified the older four-way replay and 33 barrier tests. It measured 0.707 ms versus 0.415 ms on a synthetic mixed trace. One-entry histories regressed from 0.113 to 0.132 ms. This evidence applies only to the previous CPU replay kernels. See [COMMAND_REPLAY.md](COMMAND_REPLAY.md). No gameplay traces or native FPS gains are available.

## Recovery and acceptance

Use full Git history for Alpha 2 shader generation. The local snapshot has synthetic Git parents and cannot satisfy the pinned shader-history check. Keep the upstream check intact. Validate Windows compilation, the baseline manifest, replay coverage and all new unit tests. Test driving and stationary scenes, warmed caches, identical settings, native frame times, slow frames, VRAM, roads, shadows and temporal artifacts. Do not promote a regression. To roll back, close the process and select the original Alpha 2 test copy.

## Current work

This pass starts from [69ad48a](https://github.com/NeNoModz/ReZ/commit/69ad48a2f9f8d364f0cbc66bb2547c84dec6474713515bbf4426cfa3f0ca4094). Its [Windows artifact](https://github.com/NeNoModz/ReZ/actions/runs/50590012888) is the previous checkpoint. Use the Actions run matching the new source commit for testing. All changes are experimental.

## Experimental scope and switches

Only the `genesis-iii` Cargo feature enables the combined CPU path. The existing Genesis and Alpha 2 builds remain separate. The experimental build samples `REZ_G3_DISABLE` once. Set a comma-separated list of the following names **before launching** and restart the engine to change it. Unknown names disable all nine CPU experiments. These switches are environment variables, with no new UI. Use `REZ_G3_DISABLE=all` as a CPU control. It leaves the installed shader files in use.

| Name | Change and boundaries |
| --- | --- |
| descriptors | Per-thread last immutable shape match before hashing, power-of-two heap indexing and early rejection of disjoint resource watches. Merge sorted resource watches in their input allocation. No mutable descriptor reuse. |
| decode | Checked command word splitting and exact-arity typed decoding. Store up to four barrier group headers inline. Retains original handling of truncated arguments and the original abandoned-stream cleanup. |
| parallel | Claim the first job directly for an exact unfinished FIFO prefix. Index only when both lists have at least 256 entries, their lengths are within 4× and fewer than four of the first eight positions match. Otherwise use the original scan. Preserve stable priority, duplicate handling and submission slots. Uses the existing parallel translator and worker count. |
| sync | Cache completed host fence values per destination queue under the original wait lock. A hit skips the D3D12 query and atomic write. Outside diagnostics, skip a flight completion query when the floor or queue wait already covers the latest signal. Incomplete dependencies still enqueue GPU waits. The device removal sentinel is never cached. |
| batch | Group up to 16 consecutive eligible global-only calls on folded direct-list preludes. Keep group order. For 2–8 acceleration structure builds, scan inline result and scratch intervals to decide the same UAV barriers as the tree planner. Texture, FULL, NO_ACCESS, split and compute paths keep their original calls. |
| barriers | Inherited small-batch in-place global planner from the replay branch. |
| layout | Reverse search for covering transitions. Lists with boxed ranges are marked using the existing dirty flags and reuse mip, slice and plane coordinates once the search reaches its first box. Flat-only histories use the original reverse scan. Lists with one entry or fewer use the forward scan. |
| memory | Cap the initial texture pool block by budget headroom, retaining an explicit REZ_TEX_BLOCK_MB override. Index sparse heap pages of 16–64 IDs by original rank before taking the handles lock. The existing eviction, compaction and fence rules stay in force. |
| cache | Split the shader container lookup into 16 independently locked shards keyed by the full hash. Skip conflict scans for unstarted shader variants under the compilation queue lock. Keep full key comparisons for previously started variants. |

The GPU experiment uses the AMD replacement directory shared by RDNA 2 and 3. Twenty pinned Wave32 compute shaders use direct wave counts at 50 sites. Seventeen use paired 32-bit shifts for 180 packed addresses. Three keep original address math because DXC added branches. The RX 6000 decal and indirect lighting descriptor policies still apply. Ten tiled Wave32 compute shaders replace 78 explicit first-active-lane reads. The follow-up covers 48 single-use ballots in straight-line traversal blocks across five shaders. Each active compute lane contributes to the ballot, so the lowest set bit identifies the same lane as `WaveReadLaneFirst`, including in partial waves. Linux DXC and DXV check both versions before a Windows stage can accept the changed source digest. A separate Alpha 2 shader directory is needed for a shader A/B. Do not mix individual files across unknown revisions.

## Reproduce

Run the [Genesis III workflow](https://github.com/NeNoModz/ReZ/actions/workflows/genesis-iii.yml) on the experimental branch. It fetches the pinned history, generates Alpha 2, validates the Wave32 changes, runs the replay and selected Windows tests, checks the engine hash and verifies 76 DXIL containers before uploading an experimental Actions artifact. It does not publish a release.

For a manual build run these commands from the source root in a configured x64 Windows developer shell with DXC and DXV available. Use a fresh, nonexistent destination. Omit the shader command for the CPU-only control.

```powershell
python tools/check_baseline.py
python tools/genesis_alpha2.py prepare ../g3-stage
python tools/genesis_iii_rdna.py ../g3-stage --dxc dxc.exe --dxv dxv.exe --apply
Set-Location ../g3-stage
./scripts/BUILD_AMD.ps1 -GenesisIII -CpuTarget x86-64-v3
```

The Actions archive contains an engine and AMD shader overlay only. Extract the outer Actions download, then extract the inner test ZIP into a **disposable copy** of the matching Alpha 2 version folder containing rez-engine.exe. Keep the complete installed launcher and the rest of the version files. Preserve shader files outside the overlay. Confirm the running executable's hash against build-info.json. Roll back by closing the game, removing REZ_G3_DISABLE from the launching shell and returning to the untouched copy.

## Verification limits

Local Windows-target Rust type checks use a scratch manifest without the native C++ build. The Linux shader trial used a disposable stage matching the pinned Alpha 2 shader inputs. The 20-pair DXC/DXV gate expects 108 fewer ballots, 58 fewer first-bit searches and 994 fewer SSA definitions than Alpha 2. Confirm the full-history workflow at the commit being tested. No result here proves GPU time, rendered equivalence, reduced memory use or FPS. The replay covers barrier decisions and layout queries, with draw and queue requests as inputs. It cannot prove the new submission grouping or worker timing. Validate those with real hardware before promotion.


## Worker selection benchmark

Run `rustc --edition 2024 -O tools/genesis_iii_promotion.rs` and launch the resulting executable. This synthetic test times Arc queue selection and verifies ordering. It omits live worker contention. A local comparison at 16 shuffled jobs measured 190 ns for the original scan and 539 ns for the index. At 512 shuffled jobs it measured 33.7 versus 16.0 microseconds. FIFO favored scanning even at 2,048 jobs. The threshold is conservative and needs Windows game traces. The earlier 16-entry threshold in commit 7b60ea9f is superseded. With the new adaptive implementation, a local 512-job run measured 33.4 to 5.4 microseconds shuffled and 7.5 to 3.3 microseconds FIFO. Nearly ordered jobs showed a small regression in one run, from 7.98 to 8.18 microseconds. Check representative queue mixes before promotion.

## Boxed layout benchmark

Run the command replay tool with `--stress`. The oldest boxed hit and boxed miss workloads each query 128 recorded ranges per texture. Three alternating optimized local runs pinned to one logical CPU compared the original reverse planner against the new planner with the same replay inputs. Median whole-trace time fell from 5.63 ms to 1.57 ms for the boxed hit, and from 5.61 ms to about 1.50 ms for the boxed miss. These are synthetic long-history cases. Real workload coverage and performance are pending.
