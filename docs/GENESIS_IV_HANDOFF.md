# Genesis IV experimental renderer

Start from Genesis III commit `8f824be1540833dfee975fbbd8539b999e123cd2d510b3cd0fc047ede3ab61cf`. The [Genesis III handoff](GENESIS_III_HANDOFF.md) describes the inherited controls and shader overlay. Use the [Genesis IV workflow](https://github.com/NeNoModz/ReZ/actions/workflows/genesis-iv.yml) on `experimental/genesis-iv`. This branch targets native frame times and driving stutter while retaining resolution, ray counts, quality, launcher settings, XeSS, FSR and frame generation.

## Comparing builds

Extract the inner ZIP from the Actions download over a disposable copy of the matching Genesis III version folder. Start through the normal launcher and confirm the running engine against build-info.json. Keep a separate Genesis III copy for rollback. Use identical settings and warmed caches for both stationary and driving runs. Record native frame times, slow frames, VRAM, shadows, decals, lighting and any device removal. The owner's usual comparison is an RX 7800 XT at 1440p, Series X preset and XeSS Balanced. Repeat on a discrete RX 6000 before drawing RDNA 2 conclusions.

The `genesis-iv` feature includes Genesis III. Before starting the launcher set `REZ_G4_DISABLE` to a comma-separated list. Restart between changes. Empty enables the experiments on their applicable paths. Unknown names or `all` select the Genesis III paths. Clear the variable and select the original version folder to roll back. For a clean comparison leave the inherited Genesis III switches and `REZ_RT_INSTANCE_LOOKUP` unset.

| Disable name | Experiment | Boundary |
| --- | --- | --- |
| shader | Translate constant 64-bit vector shifts as pairs of 32-bit operations on eligible AMD hosts. | Recognized register joins only. Dynamic counts and unsupported cases use the existing translator. Shader optimization flags enter shader and pipeline cache keys. |
| rt | Resolve BLAS instance addresses using a bounded packed directory on AMD. Split buckets into the otherwise unused tail for non-power-of-two sizes. | Existing table footprint, exact 64-bit key comparisons and stable duplicate order. Unrepresentable inputs, excess collisions and failed uploads retain sorted lookup. The existing explicit instance lookup setting takes precedence over automatic selection. |
| commands | Reduce repeated scans of closed recordings during parallel translation and recognize short runs of adjacent swaps. | Early priority and at least eight pending recordings for the forward cursor. Existing wake limits, wait retries and submission slot order apply. |

## Reproduction and limits

The workflow stages the same 76 AMD shader variants as Genesis III. For a manual build use the Genesis III preparation and DXC/DXV steps, then run `./scripts/BUILD_AMD.ps1 -GenesisIV -CpuTarget x86-64-v3` in the staged tree. The new translator applies to generated programs. The previous 994-definition reduction belongs to the inherited shader overlay.

Run `rustc --edition 2024 -O tools/rt_instance_bench.rs` and `rustc --edition 2024 -O tools/genesis_iv_submission.rs`, then run the resulting binaries. The RT benchmark compares sorted, packed and split lookups. At 4,095 mixed keys the synthetic mean loads were 13.94, 2.99 and 2.46. Power-of-two tables use the same buckets as the prior packed mode. Repacking consumes CPU time on each changed BLAS snapshot. A 65,536-entry fixture took about 0.92 ms locally. Check rebuild frequency during fast driving. Modeled loads and simulated queue timings cannot establish frame time or physical register use. Windows WARP checks instance words and offsets with software execution. Game performance, driver behavior and rendered equivalence require hardware.

## Local evidence

A 64-job near-FIFO simulation took 853 ns for promotion and draining against 2,282 ns on the reference. Promotion alone regressed from 768 to 804 ns for FIFO and 1,980 to 2,022 ns for reverse order. This changes submission bookkeeping only. Parallel command translation remains future work.

The shader interpreter compared three shift directions, 68 counts and 67 input patterns against a Rust reference for 13,668 comparisons. Linux tests used aborting stubs for Windows loader symbols. Check the Windows workflow separately for platform coverage.
