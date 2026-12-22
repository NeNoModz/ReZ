# REZ85 native trial 2 — latest handoff

The next experimental branch now has a live native adapter, not another player-flight guess. The previous IL findings remain in TRACE_AND_COMPATIBILITY.md. No original GTA V mod code, models, animation clips or binary were copied. The documented native animation settings layout from the MIT-licensed ViceHook (credit and license included in package) is used for the second trial.

## Implemented
- Explicit menu rows inside Iron Man | Mark 85: Run carrier probe (NPC only), Cancel / clean carrier probe. The second row Run native animation probe repeats the NPC test after ground clip playback verification. Existing force/pose flight and Alt+7 untouched.
- Use existing menu worker-fiber helper-ped/prop spawn functions. Validate a flat open area, stationary player, faded-in gameplay, on foot, no wanted level, no other detected NPC/vehicle, no noclip/freecam/teleport. Explicit offline story free-roam/no mission instruction; the SDK does not provide a verified general mission predicate. The inferred IS_PLAYER_ONLINE native is a conservative extra guard, not proof of single-player.
- Track the newly returned full 16-byte opaque entity references, expected type/model, non-player identity. Persist a same-game-session journal before movement; cleanup from script fiber only, on completion/cancel/unload and on recovery after reload. No model-wide deletion. If ownership or cleanup is uncertain, refuse new trials; quit/restart. Do not reload during a spawn (there is an unavoidable handoff window before the native returns a reference).
- One visible helper ped. Set its blocking-events flag only before measurement, leave its original physics/locomotion alone. Only its small, frozen, gravity-off cup carrier is commanded. Native attach uses the existing Spooner flags and local coordinate offset from the actual transforms. The flags are not verified for ped children; this is exactly what the experiment tests. World-space +0.5m X, then +0.5m Z, then at least 0.4s hold and 3 observations. Native attachment/parent checks, relative motion, drift, falling/ragdoll, time and identity gates. The test never moves or attaches the player.
- Result report in the REZ menu data directory: REZ85-CARRIER-REPORT.txt, plus REZ85-ANIMATION-REPORT.txt for the second test, and ViceHook.log. This can distinguish rejected attachment, failed movement, hold drift and follow with falling/ragdoll.
- Windows Actions workflow packages only the menu ASI, checksum, instructions, and reversible temporary updater. The updater checks the active Mark85 install state and matching launcher-store/live menu hashes, backs up both, verifies replacement, rolls back on failure; restores old menus before normal Mark85 disable. Original pack manifest and archive untouched.

## Validation
13 portable C++ carrier scenarios and 2 animation parameter-buffer modes pass, including stationary child, no vertical movement, unsafe/lost attachment, falling during motion or hold, drift, and cleanup. The adapter compiles in a local syntax-only check against the pinned actual ViceHook SDK header (minimal Windows-type and menu API declarations); that check does not execute game natives. Integration anchor test and Windows CI are separate gates. No real GTA game or GPU available here; no player flight, animation playback, sound suppression or graphics improvements proven. The Windows workflow must succeed before installing.

## Next
Run exactly one diagnostic on a clear flat test area in offline story free roam. A clean Follow + hold result is **NPC translation evidence only**, not a player-flight claim. The subsequent experiment must verify sustained helper pose/locomotion and eventually the player-specific path. If native attachment is refused or movement stalls, the measured log will locate the failed boundary; don't change player physics based on assumptions.


## Native animation breakthrough
In the local MIT-licensed ViceHook checkout (commit b6695dbd2a27e79718d24f888623229fc720f272), `menu/pages/animations.cpp` implements TASK::PLAY_ENTITY_SCRIPTED_ANIM using the 8-byte header + settings block. `menu/menu.cpp` M14 uses ENTITY::IS_ENTITY_PLAYING_ANIM(ped, dictionary hash, clip hash, 3) as its runtime confirmation. `menu/cliplist.h` lists the real game dictionary ambient@scenarios@stand@stretch@arms@male_a@average@base, clip base. This is a **test clip**, not a flight pose. The portable builder verifies exact byte offsets, zero padding, loop/no-loop flags and alignment; the adapter checks loading and sustained ground playback before lifting the helper, records interruption during all movement and hold samples, stops the task and releases a dictionary request it made (if the process undergoes a raw hot reload while the clip is loaded, the game may retain it cached until restart). Source credit and MIT permission notice included.

The published filename list also contains `gameplay@locomotion@airborne@skydive@freefall@normal@unarmed@idle.zcd`, `...@move.zcd`, `...@move_fast.zcd`, and `...@move_onspot.zcd` (all under anim.rpf/anim/ingame/gameplay/locomotion/clip_airborne.rpf). These are real dictionary names, but the exact clip names/poses are **not established** by the filename list; the available ViceHook header catalogue filters out locomotion clips. Extract only the relevant dictionary metadata from the user's legitimate local installation before selecting actual flight-like clips. No guess at an animation clip or GTA V identifier is used here. A clean scripted trial still does not validate animation visuals, native player control or effects.

## Beta 3.1 — input conflict hotfix
User confirms the L3+R3 shortcut enters native focus mode. Removed all raw controller takeoff gestures (including the earlier shoulder gesture), leaving the existing top-row 7 and explicit REZ menu action. Controller menu is R1+D-pad Left by default; Cross selects Take off / Land. The other movement mappings, pose hook, emitter logic, collision gates and camera recovery remain Beta 3. The raw pad polling routine is now void and cannot trigger takeoff/landing. L3 boost is ignored while R3 is also pressed. Installer requires and backs up exact Beta 3. No asset/material changes. Live testing remains required.

## Beta 4 — presentation pass
Based on exact Beta 3.1 (focus-mode toggle eliminated), accepts exact Beta 3
or 3.1 rollback records. Existing motion integrator, collision/clearance and
range/height limits unchanged. Measured neutral-clip object-space segment
vectors and local/parent quaternions are sampled under the existing build
guard. Four bounded shortest-arc two-joint chain targets extend legs and arms
during cruise and bend slightly in hover; verified parent lineage, quaternion
composition and finite bounds are required. Mode 5 is a rotation-only
experimental solver; if a chain cannot be solved the complete frame falls back
to mode 4. Counts logged; user can choose Beta 3 or native-only on the ground.
Directional repulsors use real measured foot/palm-to-parent axes, native
rotation/scale/colour and attenuated alpha plus world lights. Existing emitter
assets may ignore tint or rotate differently; previous style remains selectable.
Optional chase camera defaults OFF. Uses guarded native script-camera handles,
read-only ray probes and speed-dependent FOV. Journals an owned handle; releases
on exit/interruption/obstruction. No freecam fallback or changes to streaming.
Camera-only loss while otherwise safe holds for up to 1.25 seconds before
existing checked descent; other context gates remain unchanged.
Armor: user-supplied texture source red/gold colors exist, prior embedded
diffuse/normal changes and COLOR0 neutralization did not establish runtime
kit/albedo/garment override ownership. OpenSix metadata reader documents the
kit/garment path. Included optional read-only collector uses the previously
pinned vicerpf 0.6.0 to convert two exact local PSIN entries, filters only scalar
references for relevant parts/kit presets and deletes temp XML. No native
asset or archive modified; live report required before another material patch.
Offline tests exercise quaternion chain reconstruction with nonidentity
joint axes, fail-closed geometry, pose endpoints, nozzle Euler math and camera
grace/obstruction target. Windows CI builds the retained ASI and validates
collector fixture; live verification still required.
