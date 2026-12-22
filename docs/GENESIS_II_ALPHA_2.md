# Genesis II Alpha 2 verification

Keep Alpha 1 on hold pending resolution of the Defender detection.
GitHub Actions retains the test archive for 14 days.

Run `python tools/genesis_alpha2.py prepare <new-directory>` from a full
clone. The tool stages committed HEAD in a disposable checkout with LF
endings. It generates 56 AMD sources for the normal Cargo shader compiler.
The expected file list includes 20 optional uncapped variants. The eight
paired-mask changes cover four programs in both modes.

The Windows workflow tests the translator, builds the Genesis engine and
verifies the engine hash and the 76 expected shader outputs.

The experimental translator switches remain off by default. Test
`REZ_GENESIS_PREFIX=1` and `REZ_GENESIS_EMPTY_MASK=1` separately and
together on the RX 7800 XT. Use `REZ_GENESIS_HALF_ROUND=1` to test the
translator’s integer rounding change independently. The switches affect translated shaders only.
The staged replacement shaders include the paired-mask change and the
shorter half rounding expression in 256 ray-candidate tests across 20
shaders. The exhaustive C++ check matches all binary32 input bit patterns,
including NaN payloads. The Linux DXIL comparison found 1,792 fewer SSA
definitions across those 20 shaders and identical peak liveness at
`Proceed()`. Native register allocation and frame time require GPU testing.
Use a separate baseline and warm the caches for each run. Record native
frame times, lows and high-speed spikes at matched settings. Compare
fixed-camera lighting, motion and shadow captures before accepting changes.

## Install alongside Genesis I

Close the game and launcher. Duplicate `v2.4.0-genesis.1` in the launcher's
versions folder and name the copy `v2.4.0-genesis.2.alpha.2`. Download the
Actions artifact and extract the inner Alpha 2 ZIP into the copy. Replace
the files included in the ZIP and keep the existing runtime DLLs, mods,
and remaining shaders. Select the new version in Play. To go back, select
`v2.4.0-genesis.1`.

## RX 7800 XT acceptance runs

Compare Genesis I and Alpha 2 in alternating order with at least three
matched captures each for a GPU-heavy route and a high-speed driving route.
Use the same save, route, camera, driver, resolution, graphics, draw
distance and ray-tracing settings. Warm the shader caches separately. Use
native rendering with frame generation off for these performance captures.
Test XeSS, FSR and frame generation separately at matched settings.

Export PresentMon CSVs filtered to the game process and its rendering swap
chain. Select the same timed route segment in each capture, excluding warmup
and any initial frame interval without a preceding present. Keep at least
1,000 valid frames in each capture. Run the comparison separately for each
route.

```
python tools/genesis_frame_compare.py --pair g1-a.csv g2-a.csv --pair g1-b.csv g2-b.csv --pair g1-c.csv g2-c.csv
```

The comparison uses native FPS and the reciprocal of the mean of the
slowest 1% and 0.1% of frame times. It also reports spikes above 50 ms
per minute and the worst frame time. It checks for a repeatable improvement
in native FPS and 1% lows with no median regression in the other measures.
Check that the improvement exceeds normal run-to-run variation before
attributing it to a change.

Capture matched visual references and review lighting, ray-traced shadows
and reflections, water, geometry and texture streaming. Record peak VRAM,
budget pressure and launcher behavior. For remaining high-speed spikes,
collect a separate profiling trace with GPU pass timings and inspect CPU
submissions, GPU queue waits, and residency events around each spike before
changing scheduler or streaming policy.

## Follow-up ray-query lowering

Committed geometry now crosses the hit and lane joins as a raw index.
The translator packs that index for the console register and uses the same
raw value for diagnostics. The existing optimizer can already merge
equivalent getter calls, so measure final DXIL before attributing a runtime
gain to this change.

A DXC comparison also tested reusing the first candidate instance ID in
four screen-probe shader programs. Across standard and uncapped modes,
all eight variants retained the same number of instance ID reads and
the same peak liveness at `Proceed()`. Each gained six SSA definitions
and five conditional branches. Keep the original replacement shaders.

## Radeon loop-tail experiment

Set `REZ_GENESIS_LOOP_TAILS=1` to try the VODKA RDNA loop-tail pass on
the Radeon path used by the RX 7800 XT. The opt-in changes the shader
cache key. It applies to translated shaders. Precompiled replacements
continue to use their existing binaries.

The pass duplicates eligible control-flow tails within loops under a
code-size budget. ReZ also excludes tails that contain ray-query operations
so the driver sees those operations at their original control-flow points.
Compare native GPU time, register spills and code size with the option
off and on before adopting it as a default.

## RDNA 2 descriptor compatibility

Discrete RX 6000 cards use per-lane descriptor indices for projected decals
(`3e28ebd6128bd351`) and indirect lighting (`3e7c51f5a390d0f0`).
Both shaders keep the resulting heap access flags through uniformity cleanup.
A lane arriving from a different branch can have a different descriptor
index. Sharing a descriptor there can select an incompatible view.

The translator uses the existing adapter detection and shader cache keys.
RDNA 2 APUs are outside this device policy. `REZ_HEAP_NONUNIFORM=off`
disables the workaround for diagnosis. The loop-tail pass remains a
separate experiment.

On an RX 6000 card, check a scene with projected decals and indirect
lighting after shader preparation. Look for startup or device-removal
errors, missing decals and incorrect lighting before measuring frame
times at the same settings.
