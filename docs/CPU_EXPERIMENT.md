# ReZ CPU bookkeeping bundle

This experimental update combines four CPU-only candidates. It does not include the separate user-data projection experiment. No native-FPS improvement or gameplay parity has been measured yet.

## Switches

All four candidates default Off. Set `REZ_CPU_EXPERIMENT=1` before starting the process to enable the bundle. Individual `0`/`1` overrides are `REZ_CPU_RESOURCE_SET`, `REZ_CPU_REFRESH_CACHE`, `REZ_CPU_OWNER_INDEX`, and `REZ_CPU_FLIGHT_FILTER`.

- Resource membership: keep the original ordered vector as the sole COM owner; use an exact identity set only for larger collections.
- Refresh membership: cache only confirmed entries, using complete list/epoch/range keys. Misses use the existing lock and set.
- Owner index: retain the seqlock disjoint fast path and the original scan for small snapshots; indexed queries preserve owner-zero and the original overlap inequalities.
- Flight filter: avoid materializing already-ordered dependency information for helper sends. Do not change native waits or general cross-queue analysis.

The flags are runtime-only and do not select different shaders or PSO descriptions. Existing resource tracking, actual refresh work, fences, queue order, graphics settings, XeSS and frame-pacing policies must remain identical. Index construction overhead can offset query savings; tests do not establish FPS gains.

## A/B test

Close the game and launcher before each run. `TEST_A_CPU.cmd` explicitly disables all four candidates and uses the original path; `TEST_B_CPU.cmd` enables all four. Both invoke the same package's PLAY.cmd and executable. Keep F10 settings, route and cache warmth identical.

Compare native FPS and frame-time tails, road/texture readiness, image correctness and stability. Do not use REZ_GPU_TIMING to evaluate the owner-index path: it disables the relay path the index targets. Keep your working package and saves backed up. Reject the bundle if any component regresses output, streaming or frame times; component overrides allow isolation without rebuilding.

This is an experimental package, not a validated performance release.
