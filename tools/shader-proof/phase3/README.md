# Phase 3 — direct GPU execution: cascaded-shadow exchange

Scope: sustained GPU execution, not shader translation. Tested the existing AMD replacement 191ecaed66eea3b1, the ~1.825 ms/frame cascaded-shadow pass in the previous RX 7800 XT capture. The source matched current proof branch Git blob a2fbab2573a04a05f1fef32afe93a6d530450ff4352cf8b945be89c4d9828c13 and SHA256 2cbbda5cf0409753ea184c27b2a188a021b4837d040724c9e2f124fe2f78639e. No game process or Windows AMD GPU available here.

## Wave-local vote candidate

Two group-memory exchanges logically reduce the live/VCC predicate across each 64-thread console group. In the replacement's top-level compute flow all threads reach each exchange (live is an emulated guard, not early return). Each logical group's representative verifies its physical wave has all 64 active lanes and contains only that logical group. Since every logical group has exactly 64 threads, all four successful representative checks prove the waves partition the logical groups exactly. Four shared flags are written before the *existing* initial barrier. The group-wide conjunction is uniform. If it holds, replace both subsequent shared-word vote exchanges with WaveActiveAnyTrue(live && vcc); otherwise run the original writes, loads and barriers. No shadow sample, cascade, float math, view, dispatch, or rendering setting changed. Forced Wave64 and driver-auto variants are separate. Auto falls back when layout is unsuitable; forced Wave64 is an RX 7800 XT experiment, not an RDNA2 compatibility claim.

Proof:
- 282,240 exhaustive reduced-size layout/predicate tests and 50,000 full-size modeled exchanges exactly matched logical votes, including deliberately mixed/permuted layouts (7,500 fast and 42,500 fallback in full-size tests).
- Generic LLVM 19 gfx1101 wave64 kernel: LDS vote 31 instructions vs wave vote 14, two barriers vs zero in isolated kernel. This includes standalone initialization; the full shader retains the initial barrier and adds layout validation. Do not interpret as 55% full-shader gain. No Windows D3D12 native ISA or actual timing.
- Full candidate and auto compile under DXC 1.10.2611.19 / cs_6_6 / HV2021 / O3; DXV passed baseline, forced, auto, vector. Compare resource binding tables: identical. All three original barrier sites appear in DXIL because fallback is preserved, but two are bypassed on proven fast path. Group shared storage 32→48 bytes. Forced Wave64 may reduce occupancy; auto may choose Wave32 and add overhead. Hardware timing, not code size, decides.
- Baseline 173548 bytes, forced 173944 bytes. Original source unmodified.

## Separate vector load study — not selected

shadow_vector.py transforms only consecutive aligned read-only dwords using bounded cbv_at/raw_at addresses. Raw-load OOB behavior is per component under SM5.1 rules, documented at https://learn.microsoft.com/en-us/windows/win32/direct3dhlsl/ld-raw--sm5---asm- and https://github.com/microsoft/DirectXShaderCompiler/blob/main/docs/DXIL.rst (RawBufferLoad). No view access, arithmetic or memory order changed within groups of reads. 121,125 address/partial-OOB modeled cases passed. DXIL raw i32 load instructions 422→227, requested dwords 422→450 because unused components can survive wider masks. Native generic LLVM probe already combined both original scalar and vector forms into identical buffer_load_b128. Thus the lower DXIL count is not trustworthy evidence of sustained GPU improvement. Keep this separate; do not include vector in first hardware A/B.

## Reproduce

In a scratch directory, source is shaders/replace-amd/191ecaed66eea3b1.compute.hlsl, pinned hash checked by generators. Run shadow_wave64.py SOURCE candidate.hlsl and again with --auto to auto.hlsl; shadow_vector.py SOURCE vector.hlsl only for research. Build each with dxc -T cs_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -Fo NAME.dxil INPUT; validate with dxv NAME.dxil; get listing with dxc -dumpbin. Run check_wave64.py, check_vector.py, isa_vote.py and isa_vector.py (LLVM19 Linux required for ISA probes).

## Minimal private hardware pack

REZ-Shadow-Wave64-Proof.zip, 391577 bytes, SHA256 07f8810a2c3ebdde7cbd17e3439149af02b200b173a924e7dd6ee60bbe54ca5f. Includes only three compiled variants, selector scripts and instructions. No game/engine/launcher binaries. The selector has not been executed on Windows; it is a PowerShell 5.1-style script with hash verification, original variant backup and rollback. Use only a copied Genesis V Alpha 2.2 version folder, beside V_SHADOW.cmd. It installs candidates into existing shader-replace-amd/genesis-v/191ecaed66eea3b1.compute.dxil; top-level untouched. All variants use the exact same V_SHADOW.cmd, not V_ALL, and check 'Genesis V shadow variant loaded'. Warm each cache and reverse paired run order; record native FPS and per-pass GPU milliseconds, test frame pacing, moving shadows/reflections and no degradation to FSR/XeSS/FG. Restore original or use untouched copy if worse.

Compiled SHA256:
baseline cf1fb6cdee94b8017ff662927450ab2d65802297be5679b2b0b52f1a8f03d2ca
forced e770a702d2d06634ea4ab996085983a10bae0fda5b6b7dd617541eb0ef87e3df
auto 2e06512df4c30a5657e259dfd6d6f9216425e7db8657df33b0b76868d1af031e
vector e9e50e49e6fe8c04a7bfe13eb541efa93f692ee1851fc4da05b6fc7145794d3f (not included)

Native FPS uplift remains unknown; one 1.8ms pass alone cannot double FPS even if wholly eliminated. Production renderer untouched. No raw game files or generated shaders published to GitHub.
