# Genesis II water transmission lighting

Candidate 1aa247ed3653b616 classifies water tiles. A zero header is unlit.
For any other header, a missing bit among the first twelve guarantees a
lit result, since even an earlier zero payload means lit. Only the full
low mask requires the payload loop. The final bit-12 rule, slice order,
tile selection, counters and output mask remain unchanged.

Both shader sets have identical source and view header at Genesis I.
DXC v1.8.2505.1 compiled the AMD original and trial, and DXV validated both.
The trial tests the 0xfff mask before entering the payload loop. Both have
four static typed load sites and sixteen conditional branches overall.
The dynamic saving depends on data. Actual GPU speed remains unmeasured.

The C++ model enumerates all 8192 low-13-bit headers plus the nonzero
high-only case against 8192 zero/nonzero payload patterns. Every other high
bit combination with nonzero low bits is equivalent to that low header.
All 67117056 decisions matched. Under uniform class weighting, modeled
reads including the header fell from 111856298 to 67149818. No case needed
more reads. Zero headers and complete low masks save none. Divergent waves,
cache behavior and header distribution could erase any benefit in play.

## Reproduce

Run from the repo root with Python 3.10+, DXC, DXV and a C++17 compiler.

```sh
python tools/genesis_lighting.py --out ../lighting
g++ -std=c++17 -O2 tools/genesis_lighting_test.cpp -o ../lighting/test
../lighting/test
python -m unittest discover -s tools -p 'test_genesis*.py'
python tools/genesis_timings.py path/to/engine.log > ../timings.csv
```

Use a separate profiling run with REZ_CARD_TIMES=1. Compare equal routes
and settings. Each report lists at most 40 stretches or passes. The CSV
ranks frame-weighted reported contributions. Unlisted intervals contribute
nothing to that column but may have incurred work. Use listed_frames and
ms_per_listed_frame to spot intermittent entries. The repeated draw summary
is excluded. Graphics and compute may overlap, so never add their times to
estimate FPS. Research tags identify matching shader hashes only. Timings
may include other work in the same pass. Ignore queue gaps as shader costs.

Test against the normal build at shorelines, underwater and in dense lighting
with identical camera and temporal state. Compare tile membership, output
masks, images, GPU pass time, frame pacing and native FPS. Keep the full
acceptance criteria in GENESIS_II_WAVE.md. No trial is installed by these tools.
