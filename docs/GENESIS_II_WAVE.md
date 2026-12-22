# Genesis II wave and water experiments

These are offline candidates. Genesis I remains the benchmark and fallback.
No launcher, engine, installed shader, resolution, ray budget or quality
setting changes. Target the RX 7800 XT first. No RDNA 2 result is implied.

## AMD compute survey

Scanned 84 AMD compute files. The experiment changed 55 explicitly Wave32
programs. DXC v1.8.2505.1 compiled 55 reference and 55 candidate programs.
The validator also accepted 20 wave variants layered on the previous reads
trial. The two files beginning 1782 and afee were byte-identical after
compilation. Exclude those from further testing.

| Static DXIL metric | Reference | Candidate |
|---|---:|---:|
| SSA results | 650824 | 648723 |
| Countbits | 727 | 86 |
| Ballots | 1403 | 928 |
| Dedicated wave counts | 0 | 50 |
| Wave any-true operations | 0 | 354 |
| First-lane checks | 0 | 16 |
| Conditional branches | 26951 | 26860 |
| Inline trace sites | 385 | 385 |
| Barriers | 59 | 59 |
| Buffer and texture store sites | 697 | 697 |

The operation mix changed. Fewer Countbits alone cannot predict speed.
53 programs had fewer SSA results. Five reduced peak live names by one,
and none increased it. Compared with the previous 20 read candidates,
the combined trial reduced SSA results from 475072 to 473650 without
changing traversal or overall peak liveness in any program.

The low-bit mask has min(n,32) set bits for a uint n. Lane indices in
Wave32 are below 32. A ballot's low word covers every active lane, so
testing whether its population is nonzero is an any-true vote. Finding
the first set bit of the active mask identifies the first active lane.
Only use these substitutions at the same execution point. The CPU test
covers 65569 active masks, lane boundaries and mixed predicates. It does
not simulate driver scheduling or prove frame equivalence.

## Underwater masks

Both the ordinary and bounds-checked 16 by 16 kernels place one binary
term and one mask bit per row in disjoint halves of the same column word.
OR is order independent. Each contributing thread now issues one shared
atomic OR instead of two. Shared storage falls from 128 to 64 bytes per
group. Two barriers and two texture store sites remain in each program.
The CPU checks cover 64 single-row contributions and 65536 mixed column
pairs. The benefit depends on water coverage and driver behavior.

## Reproduce

Run from the research branch with Python 3.10+ and DXC on PATH.
The stack command uses the previous reads experiment directory from
GENESIS_II_READS.md. The water command refreshes docs/genesis-water.csv.

```sh
python tools/check_baseline.py
python tools/genesis_water.py dxc
python tools/genesis_wave.py --out ../waves --dxc dxc > ../wave.csv
python tools/genesis_wave_stack.py ../study ../waves --dxc dxc > ../stack.csv
```

## Required before adoption

Use paired runs on the same native route with warm caches and fixed
settings. Test water separately at shorelines, underwater and at partial
tiles. Compare masks and matched frames, including shadows and reflections.
Require higher native FPS beyond normal run variation, equal or better
graphics, stable frame pacing and 1% lows, reliable high-speed road and
texture streaming, unchanged draw distance, improved memory behavior and
no stability regressions. Verify XeSS, FSR and frame generation in separate
runs and retain or improve the launcher. Reject a candidate that fails
any requirement. No target GPU was available for these checks.
