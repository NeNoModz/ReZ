# Integer conversion guard elimination, opt-in prototype

Latest remote Alpha 2.2 changed translator files were fetched and hash verified by the lead. This is an isolated harness, no production repo edits or guest data uploaded. Set `REZ_GENESIS_V=intguard` or `hot,intguard` and strict float math; existing hot/all flag meanings unchanged. Experimental switch bit 21 goes in effective cache mask. Pair of patches applies to latest-original lead copies. The target transformation preserves any other use of the original float select.

For a 32-bit integer conversion of `select(fcmp oeq x, +0, +0, fmul(x, k))`, where k is a normal constant and |k| <= 2^32, eliminate the select only as a cast input. The ordered compare can only be true for zero (signed either way) or a subnormal flushed during compare. Regardless of multiplication denorm handling, |x*k| < 2^-94 in those cases (or zero), so either integer cast is exactly zero and defined. For NaN/Inf comparison is false; product and conversion remain identical, including when out-of-range cast is undefined. No change to floating arithmetic or compare behavior at other consumers.

| Shader | Sites | SSA defs baseline → new | fcmp removed | select removed | DXIL bytes baseline → new |
|---|---:|---:|---:|---:|---:|
| 39f0 | 7 | 10318 → 10304 | 7 | 7 | 104244 → 104156 |
| 48e7 | 10 | 6319 → 6301 | 8 | 10 | 56306 → 56194 |
| 5cf0 | 18 | 10651 → 10616 | 17 | 18 | 94056 → 93832 |
| b375 | 3 | 10907 → 10901 | 3 | 3 | 97816 → 97780 |
| f842 | 0 | 6797 → 6797 | 0 | 0 | 50644 → 50644 |

Hot 39f0 baseline/new SSA defs 9753/9739, bytes 101224/101136; hot f842 unchanged 6265 SSA defs and 48912 bytes. Other hot variants same as strict off. All 20 shader DXIL validations passed. Independent canonicalization of main bodies after local rewrite and dead guard/comparator deletion plus alpha renumbering: 10/10 exact line-for-line canonical matches, including unchanged CFG. No new dependency, shader model interface change, or resource/IO change.

`check_guard.c`: every signed zero and signed subnormal x for nine representative k, including observed constants and ±2^32 extremes, both casts: 301,989,888 defined cases pass. NaN and infinity ordered compare false. This models guard flushing even if multiply preserves subnormal values.

`isa_guard.py`: isolated per-lane gfx1101 LLVM 19 O3 generic kernel, not Windows D3D12 shader driver. Baseline uses v_mul, v_cmp_neq, v_cndmask, v_cvt; candidate uses v_mul and v_cvt. One fewer used VGPR (baseline v2, candidate max v1). Total generic kernel 14 → 12 instructions. No runtime native frame/FPS or driver machine code measurement. Not a guarantee of a major gain. A/B on hardware remains necessary.

Filtered Rust structural unit test passes using abort-only Linux linker stubs for unused Windows validator symbols (never commit stubs). Rejects wrong compare, wrong input, non-normal scale, oversized scale, alternate zero arm; validates signed and unsigned cast and operand permutations while retaining float-select consumers.

Files safe to share: intguard-opt.patch, intguard-switch.patch, check_guard.c, isa_guard.py, compare_corpus.py, run_corpus.sh, RESULT.md. Do not share private shader binaries or listings.
