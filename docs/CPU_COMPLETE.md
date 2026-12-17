# Complete CPU experiment package

Every change is default off and diagnostic builds retain baseline behavior. One executable contains the experiments. Runtime-only flags preserve shader-cache identity; restart between tests.

## Launch modes

All TEST_*.cmd launchers go beside PLAY.cmd in the installed version. TEST_BASELINE.cmd disables every experiment. Six final individual modes are TEST_GEOMETRY_IDLE.cmd, TEST_RESOURCE_METADATA.cmd, TEST_COMMAND_PACK.cmd, TEST_PAGER_WORDS.cmd, TEST_RT_LOG_CACHE.cmd and TEST_BOOKKEEPING_MATH.cmd. Each enables only its named REZ_ flag.

TEST_REMAINING_SIX.cmd enables only these six. TEST_ALL_CURRENT.cmd enables all 23 current switches. TEST_LEGACY_CPU.cmd enables the four previously implemented CPU-bundle features only. TEST_ALL_WITH_LEGACY.cmd combines both groups. The earlier individual and batch modes remain included and explicitly disable newer inherited settings.

The original 25-row checklist contained two overlapping/already-existing entries: redundant relay collection removal is part of sparse relay processing, and the four-feature CPU bundle already existed. Thus the final eight checklist rows reduce to six new independent switches, not eight additional algorithms.

## Scope

Geometry idle skips a drain only when upload copies, byte reservations and delayed frees are all absent. The metadata cache is scoped to the host device, stores successful immutable query results only, and retains no GPU resource references. Command packing preserves the exact native-word stream and zero padding. Pager operations preserve the existing kept-page decisions. RT warning caching retains the authoritative global once registry. Bookkeeping arithmetic preserves staging counters, submission marks and descriptor indices.

Resource descriptions continue to come from actual resources; their normalized contents are never guessed from creation inputs. Allocation metadata, format planes and exact footprint parameters can be cached; failed queries must remain retryable.

## Testing

First compare each individual mode to baseline using the same warmed driving route, graphics, resolution and XeSS settings. Compare native FPS and frame-time percentiles, and inspect roads, shadows, textures and frame generation. Then test combinations. Compilation/differential tests establish no gameplay FPS gain or graphics/pacing parity. No candidate is enabled by default merely because its unit tests pass.

## Launcher Experimental tab

Use Experimental in the sidebar to select individual CPU switches or replace the selection with a named preset. All current enables the 23 current experiments; All including legacy also enables the earlier four CPU features. Reset to baseline writes every control off at launch, overriding inherited experimental environment values. Settings are saved and applied through Play on the next start; close the running game before changing modes. Installed older engines may not implement these switches; select the complete experimental engine for these tests. Command scripts remain available and use their own explicit settings.

The ZIP is portable: ReZ-Launcher.exe and REZ-PORTABLE.txt sit beside versions/v2.4.0-complete.1. The launcher discovers that installed engine directly; no version download or installation is required. Direct test scripts are inside that version folder beside PLAY.cmd. The archive contains one runtime engine, without a duplicate nested engine ZIP.
