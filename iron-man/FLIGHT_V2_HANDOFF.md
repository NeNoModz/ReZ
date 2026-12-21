# REZ85 Flight v2 — experimental handoff

This branch is isolated from feat/rez-iron-man-mk46, the rollback reference. It replaces the freeze/collision-off/teleport movement workaround with a gravity-disabled, collision-preserving velocity adapter. No game binary or texture assets are changed.

## Controls
Equip Mark 85; wait on stable flat ground for the pose hook to capture the skeleton. Alt+7 or the menu toggles takeoff/landing, WASD camera-relative motion, Space/Ctrl ascent/descent, Shift boost, Alt+1/Alt+3 visual pulse/beam. No numpad required.

## Proof and limitations
- Native-free C++17 tests pass at 30/60/120 Hz for launch, cruise, braking, landing, blocked launch and unknown ground.
- Native adapter calls both gravity setters; exact ped physics behavior is not proven in game. It never silently falls back to freezing/teleporting.
- Procedural pose uses the build-checked bodyshape hook with semantic slots and parent-axis quaternion transforms. This is original animation logic, not a native animation clip. Capture and visual pose fidelity still need game verification; logs report unavailable slots/hook.
- The fallback when pose is unavailable is movement-only with an explicit warning, not a successful animation claim.
- No collision or freeze flags are changed by the new controller. Ground detection is engine-provided, and landing stops descent if ground is unknown. Test in open free roam away from walls and traffic.
- Thrusters are temporary lights, not particle effects. Armor materials are unchanged.
- Existing menu builds and game saves are not touched by this branch.

## Acceptance order
1. Windows build and test job succeeds.
2. On flat ground equip and wait until stable. Verify "REZ85 v2: gravity flight start pose=1" in ViceHook.log. Check pose unavailable logs otherwise.
3. Alt+7 without move keys. Verify at least 3.5 m measured climb and stable hover, not free fall.
4. WASD, boost, brake, then Alt+7 to land; check observed vs requested velocities, pose, camera and collision.
5. If game ignores gravity or pose hook, do not ship this as stable; inspect logs and revise native integration, rather than revert silently to position flight.
