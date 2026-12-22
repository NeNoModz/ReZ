# Experimental fused card-memory synchronization

Branch: `perf/rez-renderer-work-audit`, building on the earlier native FPS and packed instance lookup audits. The user authorized a deeper source rewrite while preserving graphics, pacing, XeSS and FSR.

## Source-backed cost

For GPU-local title-buffer shadows, the host compares each declared 64 KiB piece against a stored hash. In-flight readback then launches a second compute pass to fetch dirty pieces to a ring in CPU memory. The original compare reduces 64 thread hashes serially on one thread. Fetch consumes a flag written by the compare, with a UAV ordering barrier on the flag buffer between the two passes. Every dirty piece also allocates a ticket using an atomic increment on the CPU-visible ticket table.

The new opt-in path performs compare and fetch in one dispatch per run. Eight threads first sum disjoint columns of eight hashes, then thread zero sums those eight totals. All arithmetic remains unsigned modulo 2^32, producing the original four hash words exactly. A groupshared ticket connects the hash decision to the group's copy, eliminating the fetch shader's read of the intermediate flag. Flags and per-piece ticket entries are still written for the existing CPU landing code.

The ticket allocation atomic now targets a dedicated four-byte GPU-local counter, explicitly zeroed once before its first use. The CPU reads only the table's per-piece tickets, never its counter header, so no counter readback or additional per-flight copy is needed. The counter allocation, initialization upload and compute PSO live with the in-flight work. Mode selection is fixed when that work is created; it cannot switch counters while flights remain live.

## Scope and fallback

Set `$env:REZ_CARD_FUSED = '1'` before launching an engine compiled from this branch. Unset it or set it to `0` for the original path. Launcher startup preserves both values, and the flag does not invalidate the translated title pipeline warm manifest. Activation and initialization failure are logged; failed shader compilation or resource allocation retains the original two-pass path before any fused recording occurs.

The initial hash pass and non-in-flight comparisons retain the reference shader. The original global barrier before card-memory comparison and existing cross-queue waits remain. Ring slot count, landing order, dirty bytes, CPU merge rules, hash updates, skew handling, unsigned ticket wrap, the NONE sentinel and overflow fallback retain their original contracts. The existing optional card-time collector distinguishes fused work from separate compare/fetch.

For R valid runs, the fused path records R compute dispatches instead of 2R and removes the intermediate flag-buffer UAV barrier and PSO/root-signature switch. For D dirty pieces, D ticket allocation atomics target GPU memory rather than the CPU-visible counter. The copied dirty bytes and number of ticket allocations remain the same. These are changes to scheduled work and memory placement, not a measured frame-time or FPS improvement.

## Validation

The Windows workflow requires actual WARP execution of the original and fused shaders, followed by comparison of hash words, flags, ticket validity and fetched bytes. Ticket order is inherently nondeterministic across groups; tests compare the piece data associated with each valid ticket rather than requiring identical ticket numbering. It also runs the full GPU library suite, diagnostics feature build, startup switch tests and pinned-source baseline checks. The mandatory execution must print `CARD_FUSED_WARP_OK` after matching; missing execution evidence fails CI.

No target GPU timing, native FPS increase or whole-game visual parity is established by WARP. On an RX 7800 XT, measure the same warmed stationary scene and driving route with identical settings, and inspect the compare/fetch zones and total native frame time. Use `REZ_CARD_TIMES` for those zones and leave `REZ_GPU_TIMING` unset: the existing presence-based GPU timing switch disables late submissions, which this in-flight experiment requires. This option changes the synchronization implementation rather than any rendering setting or upscaler.

## Reviewed source

`host.rs` adds the conditional fused shader body, fixed in-flight pass selection and command recording. New `host/card_fused.rs` owns the separate PSO and persistent GPU counter; its WARP tests verify shader outputs. `pipeline/manifest.rs` excludes the independent host-work switch from title PSO cache identity. The baseline manifest records only these reviewed core changes, preserving previous audit exceptions.

## Recorded Windows result

Source commit `b57ed3556063a0a2439a8c4daa4d04d81c6abe88be379c80976de31da7be5c54` passed [Windows validation](https://github.com/NeNoModz/ReZ/actions/runs/50285253809). The [raw evidence artifact](https://github.com/NeNoModz/ReZ/actions/runs/50285253809/artifacts/17221853053) contains library test output, diagnostics compilation, baseline and startup-switch logs.

- GPU library: 1,000 passed, 0 failed, 38 existing GPU/manual tests ignored.
- Mandatory fused WARP test executed: 25 paired compare/fetch runs, 145 piece comparisons, reference and fused hash words equal. Flags, ticket permutations, GPU counter/header separation, full fetched slot contents and untouched padding passed independent expected-data assertions.
- Five skews (0, 1, 15, 16, 65,535), clean rechecks, one changed word, full changes, ticket wrap/NONE and ring overflow passed.
- In those paired runs, reference compare/fetch required 50 dispatches and fused required 25. Initial hash dispatches and one-time counter initialization are excluded from that count.
- Earlier packed-instance WARP test also passed again: 1,011 expected outputs across four modes.
- Diagnostics feature compilation, startup flag On/Off preservation and pinned baseline checks passed.

The WARP fixture uses DEFAULT output buffers plus readback for portability, so it validates shader behavior and separate counter binding rather than measuring CPU-visible versus GPU-local memory speed. No RX 7800 XT timing, native FPS gain, general streaming behavior or whole-game image parity is proven by this result. This remains an opt-in experiment.
