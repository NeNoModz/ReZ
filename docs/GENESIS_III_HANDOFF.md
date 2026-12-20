# Genesis III experimental handoff

Work only on `experimental/genesis-iii`. The starting point is [replay commit 3da6fd3b](https://github.com/NeNoModz/ReZ/commit/3da6fd3b624e40ee5b579164e96a9646dd5053493be9b154e2fec3787a7e0d4b). Its parent experiment used the Genesis II Alpha 2 baseline at `401bb91f`. Keep that install and its launcher untouched. No release or merge is intended.

The goal is higher native FPS on Radeon RX 7800 XT without reduced image quality, streaming, frame pacing, FSR, XeSS or frame generation. The owner usually tests at 1440p with the Series X preset and XeSS Balanced. Previous command-line launch paths lost launcher settings. Compare through the same launcher with independent copies and record settings.

[Prior Windows run](https://github.com/NeNoModz/ReZ/actions/runs/50580014249) verified the older four-way replay and 33 barrier tests. It measured 0.707 ms versus 0.415 ms on a synthetic mixed trace. One-entry histories regressed from 0.113 to 0.132 ms. This evidence applies only to the previous CPU replay kernels. See [COMMAND_REPLAY.md](COMMAND_REPLAY.md). No gameplay traces or native FPS gains are available.

## Recovery and acceptance

Use full Git history for Alpha 2 shader generation. The local snapshot has synthetic Git parents and cannot satisfy the pinned shader-history check. Keep the upstream check intact. Validate Windows compilation, the baseline manifest, replay coverage and all new unit tests. Test driving and stationary scenes, warmed caches, identical settings, native frame times, slow frames, VRAM, roads, shadows and temporal artifacts. Do not promote a regression. To roll back, close the process and select the original Alpha 2 test copy.

## Current work

The eight requested areas have experimental changes. Check the Windows Actions result for the precise revision before using an artifact.

## Experimental scope and switches

Only the `genesis-iii` Cargo feature enables the combined CPU path. The existing Genesis and Alpha 2 builds remain separate. The experimental build samples `REZ_G3_DISABLE` once. Set a comma-separated list of the following names **before launching** and restart the engine to change it. Unknown names disable all nine CPU experiments. These switches are environment variables, with no new UI. Use `REZ_G3_DISABLE=all` as a CPU control. It leaves the installed shader files in use.

| Name | Change and boundaries |
| --- | --- |
| descriptors | Per-thread last immutable shape match before hashing, power-of-two heap indexing and early rejection of disjoint resource watches. No mutable descriptor reuse. |
| decode | Checked command word splitting and exact-arity typed decoding. Retains original handling of truncated arguments and the original abandoned-stream cleanup. |
| parallel | Index only when both lists have at least 256 entries, their lengths are within 4× and the first eight entries differ somewhere. Otherwise use the original scan. Preserve stable priority, duplicate handling and submission slots. Uses the existing parallel translator and worker count. |
| sync | Cache the high-water mark of completed host fence queries separately per destination queue under the original wait lock. Never cache the device removal sentinel. Keeps GPU waits for incomplete dependencies. |
| batch | Group up to 16 consecutive eligible global-only calls on folded direct-list preludes. Keep group order. Texture, FULL, NO_ACCESS, split and compute paths keep their original calls. |
| barriers | Inherited small-batch in-place global planner from the replay branch. |
| layout | Inherited reverse search for covering transitions. Lists with one entry or fewer now keep the forward scan. |
| memory | Cap the initial texture pool block by budget headroom, retaining an explicit REZ_TEX_BLOCK_MB override. The existing eviction, compaction and fence rules stay in force. |
| cache | Split the shader container lookup into 16 independently locked shards keyed by the full hash. Keep translation identity and the existing compilation queue. |

The GPU experiment is separate. Ten pinned Wave32 shaders replace three explicit first-active-lane reads each. Linux DXC and DXV check both versions before a Windows stage can accept the changed source digest. A separate Alpha 2 shader directory is needed for a shader A/B. Do not mix individual files across unknown revisions.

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

Local Windows-target Rust type checks use a scratch manifest without the native C++ build. The Linux shader trial used a disposable clone and local snapshot in place of unavailable historical Git parents. All ten pairs passed local DXC/DXV with 10 fewer ballots, 10 fewer first-bit searches and 30 fewer SSA definitions in total. Confirm the full-history workflow at the commit being tested. No result here proves GPU time, rendered equivalence, reduced memory use or FPS. The replay covers barrier decisions and layout queries, with draw and queue requests as inputs. It cannot prove the new submission grouping or worker timing. Validate those with real hardware before promotion.


## Worker selection benchmark

Run `rustc --edition 2024 -O tools/genesis_iii_promotion.rs` and launch the resulting executable. This synthetic test times Arc queue selection and verifies ordering. It omits live worker contention. A local comparison at 16 shuffled jobs measured 190 ns for the original scan and 539 ns for the index. At 512 shuffled jobs it measured 33.7 versus 16.0 microseconds. FIFO favored scanning even at 2,048 jobs. The threshold is conservative and needs Windows game traces. The earlier 16-entry threshold in commit 7b60ea9f is superseded.
