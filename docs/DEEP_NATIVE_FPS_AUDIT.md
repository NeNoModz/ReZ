# Experimental RT instance lookup rewrite

Branch: `perf/rez-deep-native-fps`. This builds on the native FPS audit, preserving its fixes.

The instance translation compute pass previously performed a dependent binary search over the complete live BLAS table for every nonzero instance name, then fetched a separate triangle-position copy offset. This rewrite offers an exact 64-bit-key bucket lookup, bounded to 15 entries. It does not change geometry, transforms, instance masks, ordering, ray quality, resolution, streaming budgets, frame pacing, XeSS or FSR.

## Opt-in and fallback

Set `$env:REZ_RT_INSTANCE_LOOKUP = 'hash'` before launching a build from this branch. The launcher startup environment preserves this switch. Unset it to use the original search. This selects an independent host compute PSO and does not invalidate the title pipeline warm manifest. This is an experimental source change; the existing shader overlay alone does not enable it.

The directory reuses the original per-entry copy-offset allocation. Packed values combine the variable aligned host GPU address and aligned copy offset; the common address prefix lives in root constants. The uploaded table remains exactly 20 bytes per live BLAS, including its directory. Names retain all 64 bits. Stable scattering preserves the original first matching duplicate.

Packing is permitted only for 64 through 16,777,215 entries, 256-byte-aligned host addresses in one common 16 TiB region, 16-byte-aligned copy offsets (or the original NONE sentinel), and buckets of at most 15 entries. Unsupported inputs, sentinel conflicts, scratch-only uploads and failed packing or GPU slab allocation retain the sorted-table path. Original resources and snapshot lifetimes remain intact. The packing step allocates CPU vectors and adds work whenever the live BLAS snapshot rebuilds; any GPU benefit must exceed that cost.

## Proof and limits

`tools/rt_instance_bench.rs` compares exact results on 2,621,440 synthetic lookups across ten shapes. Reported load counts and maximum counts over synthetic groups of 32 queries model the search algorithm only. They are not hardware memory transactions, shader instruction counts, GPU timings or FPS. The benchmark separately measures incremental CPU packing, including allocations and teardown.

`rt/instance_lookup.rs` contains deterministic differential tests for duplicate keys, full-width names, address reconstruction, zero/missing keys, unsupported inputs and long collision chains. `rt/instance_warp.rs` must create a WARP device and execute the actual HLSL. It compares 1,011 instance descriptions, offsets and diagnostic miss counts against independently constructed expected data across original, packed diagnostics, packed release and sorted fallback modes. It cannot silently skip missing WARP support. The existing shader compiler test also compiles both paths and diagnostic variants.

The Windows workflow runs the standalone tests and benchmark, full GPU library suite, diagnostic build and startup switch test. Evidence is uploaded as `REZ-deep-instance-lookup-proof`. WARP proves compute output on those fixtures; it does not prove performance on an RX 7800 XT or visual correctness of the whole game. A native FPS improvement remains unproven until the same warmed scene and driving route are measured on the target machine. Both modes should use identical settings and warmed caches.

For hardware timing, existing `REZ_CARD_TIMES` instrumentation now distinguishes `layer: TLAS instance translation (packed)` and `(sorted)`, using the actual per-snapshot layout. These marks are disabled when the collector is off and are not isolated microbenchmarks; the collector reports its heaviest zones.

## Reviewed core change

`rt.rs` changes only instance-lookup selection, packing/upload integration, instance-translation shader logic and associated verification/instrumentation. The pinned baseline hash is updated explicitly for this reviewed optimization. `pipeline/manifest.rs` excludes this independent host switch from title pipeline cache identity, with runtime-knob regression coverage. No unrelated core source baseline is reset.

## Recorded Windows result

Source commit `bdca50707f9a24325e2a0dc23066b5ff1b8f6b7812f8d2fc663501f19c778ba1` passed [Windows validation](https://github.com/NeNoModz/ReZ/actions/runs/50271923974). The [evidence artifact](https://github.com/NeNoModz/ReZ/actions/runs/50271923974/artifacts/17216170899) contains the raw model, tests and diagnostic compilation logs.

- Standalone Rust tests: 3 passed, 0 failed.
- GPU library: 999 passed, 0 failed, 38 existing GPU/manual tests ignored. The new WARP test was executed, not ignored.
- WARP: 1,011 instance outputs and offsets matched the independently expected results in all four modes; 6 expected misses matched diagnostics.
- All five embedded shader compiler variants passed; diagnostics feature compilation and launcher switch preservation passed.
- Baseline: 485 unchanged upstream files and 55 explicitly documented source changes verified.

The two deterministic shapes at each table size produced:

| Live entries | Mean modeled loads, sorted → packed | Added CPU pack median per snapshot (µs) |
| ---: | ---: | ---: |
| 64 | 7.97 → 2.46–2.49 | 0.40–0.41 |
| 1,024 | 11.94 → 2.45–2.46 | 5.61–6.46 |
| 4,095 | 13.94 → 2.98–2.99 | 22.70–35.20 |
| 16,384 | 15.94 → 2.46–2.47 | 151.98–230.91 |
| 65,536 | 17.94 → 2.46–2.47 | 940.27–943.65 |

At 65,536 entries, the mean maximum load count over each synthetic 32-query group was 18.00 → 4.61–4.67. These are modeled search reductions, not an 86% frame-time reduction. Packing cost is paid on live snapshot rebuilds, not on an unchanged snapshot; frequent rebuilds could offset or exceed any GPU saving. Target hardware timings must establish whether the instance pass is a large enough fraction of the frame to matter. No native FPS gain or whole-game image parity has been measured.
