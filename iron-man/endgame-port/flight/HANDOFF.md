# REZ85 Player Carrier Flight Alpha
## Evidence and limits
User's ViceHook(2).log: NPC baseline Follow + hold passed twice; scripted native clip
ambient@scenarios@stand@stretch@arms@male_a@average@base / base confirmed, survived
horizontal .5m + vertical .5m and .4s hold without falling/ragdoll, cleanup verified.
The scripted clip changed the root height, so the player adapter calibrates after playback.
No local player results yet; this is deliberately a first real player-control experimental build.

## Implementation
Player carrier is default controller after Mark85 equip. Existing force-flight and NPC probes
remain available separately. The carrier is an owned invisible paper cup object, same native
attachment flags as the NPC trial. Player gravity/collision/ragdoll settings not altered.
A .5m lift and .4s sustained measured follow/playback gate precede input. Continuous
camera-relative kinematics use speed/acceleration/height/radius limits, native terrain and
short multi-ray path checks, measured follow protection, and vertical landing. Rotation adds
limited lean and roll. The native standing clip is a placeholder; final pose development
requires real clip validation and/or verified skeletal pose support. Lights are temporary.
The journal records same-session opaque references and recalibrated root height; only detach
the exact player from the exact owned parent near verified ground, then delete the prop.
No forced direct player teleport. If ground/ownership is unknown do not detach or delete;
restart without saving. Ray probes are not full swept collision. Do not use in missions,
online, or alongside other movement/spawning mods. No full game execution in CI.

## Validation
Portable motion test exercises bounds, vertical landing, invalid terrain and dt. CI builds
the actual x64 ASI from pinned inputs and parses Windows PowerShell, publishes a small
ASI/update-only ZIP. Next test: equip suit, stand in open flat area, hover, tap W,
release, ascend briefly and land. Send REZ85 PLAYER CARRIER lines from ViceHook.log.
If confirmed: raise speed/distance cautiously; test a verified native cruise clip or original
custom pose; add effect/sound, proper flight input and surroundings tests. Do not claim
player flight, animation or collision confirmed until measured on actual hardware.


## Beta follow-up (2026-12-21)
User's Alpha runtime log verified two clean takeoffs and landings, 394 sampled
clip=true/fall=false checks, and movement to 11.93m altitude. Video showed awkward
stretch pose and repeated ground holds around traffic. Beta keeps the attachment
and recovery gate, adds verified static-world floor selection, safe unknown-floor
level/ascent movement, fresh descent/landing probes, bounded faster movement,
relaxed wait native clip trial with pre-attachment fallback, stronger procedural
banking/lean, analog controller input and optional native visual boot particles.
The independent motion/chord tests cover 20/30/60/144/240 FPS. Full in-game
validation of the new paths remains required. Animationmaker's Blender guidance
does not implement native animation conversion; plan original hover, cruise,
banking and landing clips only after a skeletal export/retarget/playback route
is validated. Beta installer checks exact tested Alpha and creates a separate
backup layer. Restore Beta then Alpha, in that order.


## Beta 2 (2026-12-21): real user feedback
ViceHook(4).log: detected DualSense USB via HID, 415/415 sampled clip=1 and fall=0,
4 confirmed takeoffs, 2 clean landings, max observed surface clearance 67.57m.
19 obstacle holds, and native entity particle start returned two zero handles despite
the user enabling the option. User confirmed WASD but other keys/controller not
working, low/high blockages, and disliked hands-on-hips wait pose.
Changes: normalize generic/side modifiers, plain top-row 7 and letter alternatives,
GameInput original-reading fallback (guarded existing ABI), physical-pad and VK route
diagnostics; static terrain descent + fresh collision probes, tangential and
component-wise escape with each candidate re-probed, 1200m range/100m launch height
with explicit limits; native world-loop emitters and verified bone/local attachment
fallback positions, retry spark asset, visible screen-projected boot cores, particles
default on; new feet-together armsneutral catalog candidate, relaxed & stretch
fallbacks retain playback/lift gate. No new custom clip asset, no real runtime testing yet.
Beta 2 is a menu-only update requiring exact verified Beta; own restore layer.
