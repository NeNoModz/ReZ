# Precompiled user-data projection experiment

Separate experiment branch; default Off. REZ_USER_DATA_PLAN=1 groups adjacent ordinary root-constant words using a plan compiled once from immutable stage metadata. Other entries use the existing live path, including view-bias failure propagation. REZ_USER_DATA_PLAN=0 retains the original scalar path.

A and B use the same executable, shader output and PSO cache identity. The switch is runtime-only and changing it requires restarting the process. No measured FPS improvement is claimed. Existing tracking, fences, queue order, frame generation and Sent::constants dirty-span submission remain in place.

GPU-free differential tests cover ordinary constant spans, partial/out-of-range/missing sources, repeated output writes, overflow, table offset first-match/zero and dynamic evaluation ordering. Windows compilation, GPU parity and matched native-FPS/p99 measurements remain required. Run the same route at identical F10 settings after warming caches; reject the experiment for visual, road streaming, stability or frame-time regressions.

This artifact is an engine-only overlay, not a standalone game package. Extract it into a matching ReZ package and keep its existing shader/runtime DLL folders. Copy the supplied scripts/engine-switches.txt too, otherwise startup may strip the new flag. Use TEST_A_USER_DATA.cmd for the original path and TEST_B_USER_DATA.cmd for the projection. Both call the existing PLAY.cmd; all other settings should remain identical.

Shaders whose metadata cannot coalesce any consecutive words keep the original path even when B is selected.
