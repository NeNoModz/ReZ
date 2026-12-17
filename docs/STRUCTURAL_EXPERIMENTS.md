# Structural CPU experiments

All changes are default off and independent. Diagnostics retain the original algorithms. The previous flight metadata change is included, also default off. Runtime-only switches do not change shader-cache identity.

Place these scripts beside PLAY.cmd in an installed version directory (the packaged runtime ZIP includes them):

| Script | Enabled |
| --- | --- |
| TEST_A_BASELINE.cmd | None |
| TEST_B_JOURNAL.cmd | REZ_JOURNAL_PRUNE=1 |
| TEST_C_DESCRIPTOR.cmd | REZ_DESCRIPTOR_BLOCKS=1 |
| TEST_D_FINALS.cmd | REZ_FINALS_PRUNE=1 |
| TEST_E_GEOMETRY.cmd | REZ_GEOMETRY_INDEX=1 |
| TEST_F_COMBINED.cmd | All four plus REZ_FLIGHT_METADATA=1 |

Every script explicitly sets all experiment flags; older CPU-bundle features are disabled in each. Restart between tests. First compare each single change with A on the same warmed driving route/settings; combined mode is for interaction testing after individual checks.

The changes target journal extraction, descriptor range searches, stale final-range bookkeeping, and geometry free-space searches. They must preserve upload bytes, allocation choices, CAS/merge order, resource lifetimes, synchronization, graphics and XeSS behavior. Narrow paths fall back to the original algorithm when eligibility cannot be established.

Source/differential tests do not establish native FPS gains or gameplay parity. Compare native FPS and frame-time percentiles as well as roads, shadows, texture streaming, and XeSS output. Use A to revert. Do not clear shader caches for this test.

Journal pruning applies only to ahead-covered non-guarded refreshes with cold-skip active; copied and verification locks span extraction and planning, and original guard/kernel/piece paths remain fallbacks. Geometry uses an optional per-buffer AVL maximum-run index synchronized with the ordered free map; the original outer buffer order and sparse-allocation failure behavior remain unchanged.
