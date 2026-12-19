# Genesis II shadow study

Keep both candidates experimental. Genesis I at 5e8c5d5 is the reference.
The earlier study archive was unavailable, so the conversion candidate was
reconstructed independently. This covers the 20 RTShadowTrace programs in
each of the standard and AMD sets, using default defines.

| Set | Variant | SSA results | Scalar i32 loads | DXIL bytes |
|---|---|---:|---:|---:|
| Standard | Original | 488408 | 244 | 4016536 |
| Standard | Sample math | 488215 | 220 | 4014328 |
| Standard | Conversions | 478424 | 244 | 3953184 |
| Standard | Both | 478231 | 220 | 3950964 |
| AMD | Original | 493153 | 244 | 4147284 |
| AMD | Sample math | 492960 | 220 | 4145056 |
| AMD | Conversions | 483169 | 244 | 4083804 |
| AMD | Both | 482976 | 220 | 4081556 |

Each set retained 256 static inline trace call sites. These totals sum
unweighted programs. They cannot predict rays executed or frame time.
Peak live SSA names were unchanged for every shader, counting one per
result including handles and aggregates, with phi operands on incoming edges.
No physical register or occupancy claim follows from this count.

For each set, 12 shaders use masked indices into interleaved XY pairs.
The check enumerates all 56 positions in original order and verifies both
axes. The other table data stays intact. Conversions remove inverse bitcasts
on uint loads and the unused X component in a packed half pair. X occupies
only bits 0 through 15. Its sign is bit 15, normal magnitudes clamp at
31744, NaN magnitudes fit 15 bits and subnormals shift a 24-bit significand
by at least 14 before rounding. The high-half extraction retains Y's
original rounding. These arguments cover the local edits. Rendered frames
still require comparison.

## Reproduction

Use a fresh output directory and Python 3.10+ from the repository root.
The recorded run used Microsoft's Linux DXC v1.8.2505.1, cs_6_6, -O3 and
-Qstrip_reflect. For 16 unchanged sample paths, the combined results reused
the identical conversion source, giving 144 compilations for 160 rows.
The commands below rebuild all 160 and 40 additional AMD pixel trials. Omit --dxc for source overlays alone.

```sh
python tools/check_baseline.py
python tools/check_genesis_shadow.py
python tools/build_genesis_shadow.py --out ../shadow-study --dxc dxc
python tools/genesis_shadow_metrics.py ../shadow-study > ../shadow-results.csv
```

See genesis-ii-shadows.csv for individual results. Before considering adoption,
compare the four variants in the same replay at fixed native resolution,
with upscaling, frame generation and caps disabled. Warm caches, alternate
run order and repeat. Compare shadow masks across temporal phases, ray counts,
GPU pass timestamps, median frame time and 1% lows. Require equivalent output
and repeatable performance improvement beyond run variation on target GPUs.

## AMD pixel-coordinate follow-up

The recovered transcript described redundant signed pixel conversions. This is
a separate candidate from the half-pair experiment. Rebuilding from the pinned
source reproduced the eight reported full-resolution results exactly. In those
eight, 64 signed casts and 320 SSA assignments disappeared. Peak SSA names
live just before a RayQuery Proceed call fell by four in each. The other
12 reduced-rate passes saved 60 signed casts and 120 SSA assignments with
unchanged traversal peaks. Whole-program peaks fell in six of the 20.

| AMD variant | Signed to float | SSA assignments | Inline trace sites |
|---|---:|---:|---:|
| Genesis I | 816 | 493153 | 256 |
| Pixel only | 692 | 492713 | 256 |
| Sample math and half cleanup | 816 | 482976 | 256 |
| All three | 692 | 482536 | 256 |

The transformation is restricted to reviewed IDs in the pinned shaders.
Packed tile coordinates start at most at 255 times 16, with offsets up to
15. Untiled dispatch IDs are below 65536 per axis. The X dimension expands
by at most 8 lanes times 2 and Y by 4 times 4, including the in-cell sample.
Replacing a low bit with a quad selector keeps each result below 2^21.
Nonnegative values in this domain have identical int32 and uint32 numeric
values and exact float32 representations. Signed offsets remain untouched.

After the build above, run
`python tools/genesis_pixels.py --report ../shadow-study > ../pixels.csv`.
This checks all 2097152 integer inputs and reports the two live-value metrics
separately. Compare with genesis-ii-pixels.csv. The recorded run reused
the earlier compiled baselines and checked regenerated HLSL byte for byte.

Target RX 7800 XT first. Defer RDNA 2 specialization. Retain Genesis I until
native GPU testing confirms a repeatable gain at equivalent or better quality,
including fast road streaming, stable pacing and memory usage. Verify XeSS,
FSR and frame generation separately and retain launcher functionality.
Mod compatibility is optional. No runtime path is switched by these tools.
