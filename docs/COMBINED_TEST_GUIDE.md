# REZ combined native-FPS test update

This is an AMD update for an existing REZ package, not a standalone installation. It includes the optimized engine, its matching AMD shader pack, the earlier RT shader experiments, and the latest probe histogram experiment. Existing game files, launcher, runtime DLLs, XeSS/FSR files and mod-menu files are reused.

PowerShell 7 is required. The buttons find both standard installations and the launcher's private portable copy. If neither exists, run `winget install --id Microsoft.PowerShell --source winget` in Command Prompt, then close the terminal completely and reopen it.

1. Close the game. Copy your existing REZ renderer folder to a short path such as `C:\REZ-Test`. Keep the original renderer folder untouched. The game installation itself does not need copying.
2. Extract this update into `C:\REZ-Test`, replacing the engine and AMD shaders in that copy. Keep the existing `PLAY.cmd`, launcher and runtime folders there.
3. Start `TEST_0_CORE_ONLY.cmd` for the updated core with optional experiments off. Start `TEST_6_ALL.cmd` to try every experiment in this pack together. The other buttons isolate one optional experiment at a time.

| Start file | What it enables |
| --- | --- |
| `TEST_0_CORE_ONLY.cmd` | Updated engine and baseline AMD shaders; optional modes off |
| `TEST_1_PACKED_RT.cmd` | Core plus packed BLAS instance lookup |
| `TEST_2_FUSED_COPY.cmd` | Core plus fused card compare/fetch and GPU ticket counter |
| `TEST_3_TRIANGLES.cmd` | Core plus triangle-only RT specialization |
| `TEST_4_VECTOR_LOADS.cmd` | Core plus exact vector triangle-position loads |
| `TEST_5_PROBE_BINS.cmd` | Core plus probe histogram wave matching |
| `TEST_6_ALL.cmd` | All five optional experiments, compiled together where they overlap |

Core fixes are automatic in every mode: CPU queue/allocation/copy improvements, removal of release shader debug counters, and duplicate initial-page hash removal. `CORE_ONLY` is therefore an updated-core baseline, not a pre-update engine. To compare those automatic fixes, start your untouched original renderer through your normal REZ launcher with the same saved choices. A raw original `PLAY.cmd` can use different defaults.

Each test reads the saved launcher profile through a small native helper built from the launcher's own settings mapping. It applies the same frame generation, F10 options, resolution, HDR/RT, memory choices, game folder and cache path, while explicitly targeting the updated engine in this test folder. The selected experiment is applied afterward. Launcher configuration and game-menu settings are not rewritten, and process environment changes are restored on exit. The console identifies the configuration file and selected profile summary.

The usual profile is `%LOCALAPPDATA%\ReZ\launcher\config.json`. If your launcher uses another profile, put its full filename in `perf-tests\launcher-config-path.txt`. Missing or invalid profiles produce an error instead of silently starting with default settings. Save your choices in the launcher before starting a test. These buttons remain separate from the experimental tab.

The portable CPU-Complete launcher's VRAM percentage and explicit CPU switch choices use its current mapping too. If an enabled saved CPU switch has no implementation in this different audit engine, the console names it; carrying over a switch does not add that implementation to the engine. The engine and shaders are unchanged by the launcher repair.

## Useful comparison

Use the same save, resolution, upscaler preset, frame generation and driver settings for every run. Let each mode finish pipeline learning and warm its cache before measuring. Keep a save backup, and close the game between modes.

First compare `CORE_ONLY` and `ALL` on the same stationary scene and driving route. Record **native/rendered FPS**, frame time and visible stutters; generated/display FPS alone cannot prove a native improvement. Alternate the two modes and repeat each measurement three times. Use the same duration and route; do not include loading, menu time or first-run shader compilation.

If `ALL` is slower, compare each individual button against `CORE_ONLY`. Check roads, shadows and reflections while driving. A mode that crashes, changes the image or worsens native frame time should stay off even if its static GPU-work counts are lower. If FPS is capped, compare frame time/GPU utilization or use the same uncapped setting in both modes before drawing a conclusion.

| Mode | Warm run 1 native FPS | Run 2 | Run 3 | Frame time / stutters | Image or streaming differences |
| --- | --- | --- | --- | --- | --- |
| Original folder | | | | | |
| Core only | | | | | |
| All experiments | | | | | |
| Individual mode | | | | | |

The pack verifies its engine and shader checksums before launching. It assembles each shader trial from the audited file list, avoiding stale replacement files. Use your normal REZ launcher to start the untouched original version and return to your old renderer; delete the test copy when finished if you no longer need it. Core and shader tests have passed compiler and software-GPU checks, but a native FPS gain or whole-game image parity on an RX 7800 XT has not yet been established.
