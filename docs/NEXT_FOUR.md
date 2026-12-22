# Indexed CPU experiments

One engine executable contains all nine current structural experiments, each default off. Diagnostic builds use baseline behavior. These runtime-only switches do not alter shader-cache identity.

| Launch script (beside PLAY.cmd) | Enabled |
| --- | --- |
| TEST_BASELINE.cmd | None |
| TEST_PLANNER.cmd | REZ_PLANNER_INDEX=1 |
| TEST_RELAY.cmd | REZ_RELAY_SPARSE=1 |
| TEST_OVERLAP.cmd | REZ_GEOMETRY_OVERLAP=1 |
| TEST_SNAPSHOTS.cmd | REZ_FLIGHT_SNAPSHOTS=1 |
| TEST_NEXT_FOUR.cmd | These four only |
| TEST_ALL_NINE.cmd | These four plus the previous five |

All scripts explicitly set all experiment flags and disable the older CPU bundle. Restart between tests and use identical warmed routes and graphics/XeSS settings. First compare each single test with baseline, then combinations. Native FPS benefit and gameplay parity remain unmeasured.

Planner overlap reports replay original ordinals and preserve source-before-destination checks, duplicate owner spans, and baseline fallbacks for small/overflow cases. Relay processing validates original flags/tickets before enumerating flagged pieces in original plan/range/piece order. Geometry overlap buckets preserve matching and final address sorting. Flight snapshots cache only numeric ranges under LINE and invalidate at every canonical publication; resource holds and IN_AIR publication remain unchanged.
