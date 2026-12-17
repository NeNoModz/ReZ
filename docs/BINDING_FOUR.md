# Binding and marker experiments

One engine includes all seventeen experimental switches, default off and independent. Diagnostic builds retain the baseline algorithms. Runtime-only settings preserve shader-cache identity. Restart between tests.

| Launch script, beside PLAY.cmd | Enabled |
| --- | --- |
| TEST_BASELINE.cmd | None |
| TEST_MARKER_BATCH.cmd | REZ_JOURNAL_MARKER_BATCH=1 |
| TEST_USER_DATA_PLAN.cmd | REZ_USER_DATA_PLAN=1 |
| TEST_ROOT_BIND_OPS.cmd | REZ_ROOT_BIND_OPS=1 |
| TEST_UPLOAD_INDEX.cmd | REZ_UPLOAD_INDEX=1 |
| TEST_BINDING_FOUR.cmd | These four only |
| TEST_ALL_SEVENTEEN.cmd | Previous thirteen and these four |

Every wrapper sets all experiment values and disables the older CPU bundle. Compare individual tests to baseline using identical warmed driving routes and graphics/XeSS settings before combining. Check native FPS, frame-time percentiles, roads, shadows, texture streaming and frame generation. No FPS gain or gameplay parity is established yet.

Marker batching preserves logical notes, write chronology and the final mark for each chunk, flushing before reads and guard release. User-data projection groups only adjacent ordinary constants and reads current roots at bind time; missing roots and dynamic words retain their original paths. Root operations classify immutable shader slots after final host root parameters are assigned; live RT, memory, root, refresh and hold operations remain ordered at each bind. Upload-block indexing uses original ordinals with a linear small-list path and fallback for overlap/overflow; reset clears the index and cuts retain it while discarding the same copied views as before.
