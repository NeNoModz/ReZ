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
The commands below rebuild all 160. Omit --dxc for source overlays alone.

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
