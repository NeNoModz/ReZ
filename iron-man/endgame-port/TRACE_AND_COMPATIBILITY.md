# Endgame flight trace and next ReZ experiment

Status: static evidence complete for the recovered IL subset; **no verified Endgame flight algorithm, no playable port**. No game or supplied binary was executed. The original package, proprietary assets and recovered method bodies remain outside this repository. Keep the existing flight V2.1 build as the rollback.

## Evidence
- Managed assembly inspected: SHA-256 `a1f1d2e0f155b41f14d2dd7a3cd8749fd5e3935e215cf1072e4ed918ef00654f`.
- Static extraction ZIP: SHA-256 `3b53e5d371a5bc13fc0f8c6df085bbd5266b7cb5a459e652c09c0d92cc67bbb3`.
- Local CIL decoder parsed all 8,721 extracted nonempty method bodies (0 decode failures, normal-entry branch target/CFG traversal succeeded for all). Matched 20,129 unique direct MethodDef edges. This is a width/normal-entry control-flow check, not a CLR verifier or an exception/delegate/native call graph.
- Important correction: four direct set_Position calls point to System.IO.Stream (MemberRef 0x0A0003EB), and the single get_IsAttached call points to System.Diagnostics.Debugger (0x0A000419). None are movement calls. The five call sites were resolved against actual metadata TypeRef ownership, not by spelling alone.
- The table below lists genuine GTA-specific references with zero direct call operands and zero raw occurrences of their exact four-byte metadata token in the recovered IL. This is a negative observation only; it does NOT establish absence of gameplay functionality.

| MemberRef | Name |
| --- | --- |
| 0x0A000517 / 0x0A000560 | GTA.Entity.set_Velocity / get_Velocity |
| 0x0A000518 | GTA.Entity.set_HasGravity |
| 0x0A000521 / 0x0A000523 | GTA.Entity.set_FreezePosition / set_IsVisible |
| 0x0A00053E | GTA.World.CreateProp |
| 0x0A00054E / 0x0A000709 | GTA.Entity.AttachTo |
| 0x0A000552 / 0x0A000588 | GTA.Entity.IsAttached / IsAttachedTo |
| 0x0A0005CF | GTA.Entity.set_Position |
| 0x0A0005ED / 0x0A000614 | GTA.Entity.set_IsCollisionProof / set_Rotation |
| 0x0A000615 / 0x0A00064E | GTA.Camera.AttachTo / set_Position |
| 0x0A00062A / 0x0A0006C2 | GTA.Entity.ApplyForce |
| 0x0A000664 | GTA.Tasks.ClearAnimation |
| 0x0A00068F | GTA.Ped.get_IsFalling |

5,149 MethodDef rows have no RVA; many have runtime implementation flags (2,490 constructor and 2,489 Invoke flag patterns). Indirect dispatch, delegates or runtime implementation are plausible explanations, but no actual flight call order was established. The investigation does not infer a carrier from CreateProp/AttachTo strings or try to defeat licensing controls. REA engine was unavailable; the results are from the local metadata/IL reader, not REA.

## ReZ compatibility (pinned menu SDK)
Supported signatures in the local ViceHook header, not yet verified for player-ped attachment:

- `ATTACH_ENTITY_TO_ENTITY` (0x54F86920946442C7), `IS_ENTITY_ATTACHED_TO_ENTITY` (0x6B68FAC1EAB5C3AD), `GET_ENTITY_ATTACHED_TO` (0x75A99B7EA928EC77), `DETACH_ENTITY` (0x4071352C9B321629). Existing spooner applies native attachments to objects; solid attachments are a distinct manual follow implementation.
- `SET_ENTITY_COORDS_NO_OFFSET` (0x53E25C7ADC65CCAE), `SET_ENTITY_HAS_GRAVITY` (0x5EF7C058F31248D7), `SET_ENTITY_VELOCITY` (0x91692E90E3664484), `APPLY_FORCE_TO_ENTITY` (0xCCC0F63B0EA170A2). Availability does not prove acceptance by the player locomotion state.
- `IS_ENTITY_IN_AIR`, `IS_PED_FALLING`, `IS_PED_JUMPING` and `TASK_JUMP` exist. V2.1 already uses jump/force; prior feedback showed falling animation/screams with older flight attempts.
- `REQUEST_ANIM_DICT`, `HAS_ANIM_DICT_LOADED`, `IS_ENTITY_PLAYING_ANIM` exist, but this header does not expose a verified TASK_PLAY_ANIM/PLAY_ENTITY_ANIM signature. Do not import GTA V animation native hashes or assume its clips and skeletons are compatible.

## Independent evidence gate: carrier probe
New original portable C++ state machine in `probe/carrier_probe.h`, NOT integrated into menu and NOT a flight controller. It requires a native adapter which has not yet been written/tested. It distinguishes native parent acceptance from actual measured motion and notes falling state at the successful movement samples.

Adapter requirements:
1. Explicit opt-in, offline story mode only; clear private test area, no mission, no traffic. Spawn a disposable helper ped and ordinary small game-owned object via verified menu worker fiber functions. Never attach or move the player. Keep exact handle-generation/ownership records, and use only objects created by this probe.
2. Record stable initial positions, verify the ped is alive/unattached and the carrier is stable. Set up a safe collision-free space; no global collision or physics changes. Attach the helper using verified native signature, then verify both reported parent and attachment. Log native flags, handles, positions, monotonic time and falling state. If the native call is rejected, stop.
3. Move only the owned carrier exactly +0.5 m in world X once. Then, only if both entities followed within tolerance, move +0.5 m in Z once. Sample the actual parent and child transforms on separate frames; do not move the child directly, reset its tasks or fake a success. Movement tolerance 0.12 m; over 0.8 m actual movement on either step aborts. Each stage max 1 s, whole measurement max 3 s. No repeated movement on timeout. No animation assertion from attachment alone.
4. Measure falling at the accepted motion samples. FollowedButFalling is not a successful alternative to locomotion. Followed is still only evidence of helper-ped translation, not proof of sustained no-fall flight, audio or player compatibility. Collect multiple frames and animation state in runtime adapter before further testing.
5. Cleanup must be idempotent, detach only the exact owned ped from this carrier, and verify destruction of both original entities before reporting done. Invalid context, nonfinite transforms, attachment loss, excessive motion, timeout or cancellation all request cleanup. If ownership is lost, never act on a reused handle; report unverified cleanup and stop normal probe execution. Use the same cleanup when the mod unloads. Do not wire to a gameplay hotkey until native lifecycle and cleanup are verified.
6. Only after native proof: separately identify compatible animation playback (or original procedural pose), check helper-ped visual response, and then consider a guarded player test. Keep V2.1 untouched. Support top-row numbers / TKL and 60% keyboards without numpad dependence.

## Offline verification
```sh
cd iron-man/endgame-port/probe
g++ -std=c++17 -O2 -Wall -Wextra -Werror -pedantic test_carrier_probe.cpp -o /tmp/carrier-test
/tmp/carrier-test
```
11 simulated scenarios passed: horizontal/vertical follow, stationary child, vertical-only failure, lost attachment, excessive movement, cancellation, nonfinite observations, nonmonotonic time, missing entity, pre-attached starting state, and follow while falling. Tests also enforce verified cleanup before Done. These synthetic samples do not establish engine behavior. No new ASI or game assets should be installed from this branch at this milestone.
