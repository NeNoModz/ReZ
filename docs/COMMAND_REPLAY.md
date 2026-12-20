# Genesis II CPU command replay

This branch uses Genesis II Alpha 2 at `401bb91f` as its reference. Both experiments are off by default. The launcher, shader sources, XeSS, FSR, frame generation and submission policy are unchanged. This is an offline CPU experiment. No game FPS or image-quality result has been measured.

## Run without the game

On Windows, download the **REZ-offline-command-replay** Actions artifact, extract it and run both tools in PowerShell. With no argument they generate the same synthetic workload. To build them from the repository root with Rust 1.88 or later, use the following commands.

```powershell
rustc --edition 2024 -O --test tools/command_replay.rs -o replay_tests.exe
.\replay_tests.exe
rustc --edition 2024 -O tools/command_replay.rs -o command_replay.exe
rustc --edition 2024 -O --cfg count_allocations tools/command_replay.rs -o replay_allocations.exe
.\command_replay.exe
.\command_replay.exe --stress
.\replay_allocations.exe
```

The writer test launches the ignored child test in its own process. Tests check 60,000 ordered global barrier results with merging on and off plus 4,000 composite-mask cases, large split batches, 64,000 layout queries, invalid ranges, list isolation, file round trips, negative base vertices, duplicate list submissions, signal/wait order and rejection of corrupted answers.

The replay runs the same Rust planning functions used in the engine. Alpha 2 merges into a new vector and applies all covering texture transitions in order. The barrier candidate compacts groups of up to 64 entries in place. It computes coverage against the complete merged set before removing anything. Larger ordinary groups use the original path. FULL collapse keeps split halves when merging is enabled. With merging disabled, only duplicate removal and FULL collapse apply. The independent layout experiment stops the reverse scan at the newest covering transition. Older hits and misses may still scan the entire history.

## Capture a real trace

Use a disposable Alpha 2 build tree with its usual shader preparation and build environment. From that tree build the reference recorder. The extra feature is independent of the existing shader replay feature.

```powershell
cargo build --locked --profile amd -p rez --features rez-gpu/genesis,command-trace
```

Use the resulting `target\amd\rez.exe` as the engine in an isolated test copy with matching Alpha 2 files. In the same shell, set a fresh output path and start the test launcher with the usual game settings. The launcher and engine need to inherit these variables.

```powershell
$env:REZ_COMMAND_TRACE = Join-Path $env:TEMP "rez-$([guid]::NewGuid()).rzc"
$env:REZ_COMMAND_EVENTS = '32768'
```

Recording starts at the first hooked call. It creates a new file, buffers events until the next execute request after the target and writes a footer. Hard stops are 131,072 events or 16 MiB at an event boundary. An early exit may leave an empty file. Check that it ends in END and the event count. Traces contain numeric command data with process-local identity tokens. Address reuse can alias tokens across object lifetimes. Recording adds locking and disk I/O and can affect pacing. Exclude recording runs from game benchmarks.

```powershell
.\command_replay.exe $env:REZ_COMMAND_TRACE
.\replay_allocations.exe $env:REZ_COMMAND_TRACE
Remove-Item Env:REZ_COMMAND_TRACE, Env:REZ_COMMAND_EVENTS
```

One reference recording exercises both implementations offline. An optional second file enables strict equality of the entire decoded event stream including IDs, arguments and order. Independent gameplay runs may differ because of scheduling and token assignment. Use this mode only for identical input sequences.

## What is verified

Each B record stores the normalized global barriers before merging and the exact ordered output. T adds a texture transition to its recording epoch. L checks the dirty-list lookup against its observed layout with the submitted starting value supplied by the trace. C checks direct dispatch normalization after successful binding. D and I are direct draw requests before filtering. E records the ordered host list parts after thin-list conversion. S and W record queue signal and wait requests at entry. Each reset has its own recording ID. The replay keeps unrelated textures in the history and checks the prefix visible at each query.

Draw arguments, transition inputs and queue requests are fixed inputs to both planners. Their order is compared between files, not independently derived by a second submission backend. This recorder does not reproduce raw guest packets, descriptors, indirect draws, GPU fence completion, execution timing or pixels. Tokens and events reflect hook order. The synthetic benchmark includes 64 lists, 8,192 transitions, 4,096 queries with a mix of recent hits and misses, 2,048 global batches and 64 execute requests. Its locality is deliberately favorable to the newest-first search.

The four columns show Alpha 2, `cpu-barriers`, `cpu-layout` and `cpu-plan` (both). The tool rotates the order for one warm-up and nine measured rounds. Timing includes replay bookkeeping and input copies, excludes parsing and validation, and uses a separate build for allocation counts. On the synthetic mix the two barrier builds remove all 2,048 warm allocation calls. This does not measure frame time.

Use `--stress` to check one-transition lists, newest and oldest hits, full misses and duplicate pairs with merging off and on. The one-transition case has shown slowdowns in local runs. Treat tiny timing differences cautiously. Keep layout lookup independently selectable and check real history lengths before promotion.

On the Genesis III branch, the replay follows the runtime cutoff that keeps one-entry histories on the forward scan. It exercises both the original flat-history reverse scan and the range-aware scan. The extra `--stress` cases cover an oldest hit and a miss with boxed ranges. See [Genesis III handoff](GENESIS_III_HANDOFF.md) for results.

## Promotion criteria

Keep the candidate opt-in pending representative driving and stationary traces. Check trace coverage and exact results before comparing costs. For a hardware A/B, build both engines from the same Alpha 2 tree with the same AMD compiler settings, enabling only `rez-gpu/genesis` for the reference and adding `cpu-barriers`, `cpu-layout` or `cpu-plan` for each candidate. Omit `command-trace` from both. Compare warmed native frame times, slow frames, streaming, shadows and image quality on the same route with the same XeSS or FSR settings. Keep Alpha 2 as the fallback if the gain is absent or any regression appears.
