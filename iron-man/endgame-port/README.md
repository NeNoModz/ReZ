# Endgame compatibility research

Input: IronmanV-EndGame - GTA Enhanced.zip, user supplied. Static inspection only; no binaries executed or copied into this repository.

Main OIV contains IronmanV3EG.ENdll (4,020,736 bytes), NAudio.dll, DirectShowLib-2005.dll, WAV sounds, YTD textures, YPT particles and YDR props including nibauxprop. Suit OIV contains INI profiles. No standalone animation dictionary or source was identified. README explicitly requires separate ped models.

Assembly strings include TFlightSpeedMode, set_Velocity, get_Velocity, ApplyForce, AttachTo, ClearAnimation. These are references, not proof of call order or of a carrier-based flight implementation. Do not assume GTA V native signatures or bone IDs are compatible with VI.

Port gates: recover method-level call graph using a managed IL reader; verify native equivalents and animation playback on installed ViceHook; test airborne physics and attachment carrier independently; map semantic skeleton bones; create original animation assets if no compatible clips exist; integrate original effects and HUD; test cleanup and landing. Keep original assets local until licensing is verified. Existing V2.1 branch is rollback reference.

## Latest handoff

See [TRACE_AND_COMPATIBILITY.md](TRACE_AND_COMPATIBILITY.md) for the completed CIL trace, corrected API ownership, and acceptance gates. The [carrier probe](probe/carrier_probe.h) and [tests](probe/test_carrier_probe.cpp) are independent original code; eleven offline scenarios pass. The native adapter and actual in-game validation remain pending. No new playable build or ASI is provided at this stage.

## Current native trial

See [NATIVE_TRIAL.md](NATIVE_TRIAL.md). Native helper-ped carrier adapter is now integrated; 13 offline proof scenarios pass. The previous 11-scenario/adapter-pending milestone above is historical. The diagnostic Windows build is produced by the REZ85 native carrier probe workflow; no player flight is proven yet. Use its reversible test updater only after CI succeeds.
