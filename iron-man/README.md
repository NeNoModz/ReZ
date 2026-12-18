# REZ Iron Man — Mark XLVI

Target selected by the user: the Civil War Mark XLVI, mechanical armour.
This branch is development source, **not an installable Iron Man mod**.
The Spotify package and released menu are unchanged by these files.

## Implemented and checked

- Engine-independent C++ controller for suit deployment, hover/cruise/boost,
  controlled landing, faceplate timing, repulsor cooldown, charged unibeam,
  reactor/thermal state, and restoration requests on loss of the player/rig.
- Mandatory asset and rig gates: without both, no suit mode or weapon event.
- Velocity easing that stays consistent across frame rates; invalid inputs,
  paused frames and frame stalls cannot make unbounded impulses or attacks.
- A read-only GLB/glTF intake script that reports meshes, weighted primitives,
  joints, named faceplate candidates, materials, textures and preparation gaps.
  It always reports `game_ready: false`: a Blender model is not a game resource.

These are controller events/math, not game-validated flight or weapons. Reactor
numbers and speeds are provisional gameplay tuning, not claims about movie canon.

## Asset and game integration still required

The full feature needs the actual licensed Mark XLVI mesh/textures, a checked
game skeleton and pivots, moving faceplate and segmented armour or compatible
skinning, flight/landing poses, effects anchored to palms/boots/chest, collision
handling, aim/impact logic, sound, HUD and a game adapter. None is represented
as working merely because the controller tests pass.

Candidate source: **Iron Man mark 46**, jamesmiller, CC BY 4.0:
https://sketchfab.com/3d-models/iron-man-mark-46-ac34a9dfbd5347d0814bff7793a8310b
The live official download requires Sketchfab sign-in. The model has not been
downloaded, inspected, rigged or redistributed. Its page's licence is recorded
for attribution once it is actually used; the actual downloaded contents must
be inspected before deciding whether it is suitable. No preview geometry is scraped.

The checked toolchain offers a promising addon route:

- `vicerpf` commit `d696151def7271219c0ada5e55b4aeda8bc70b55` allows writing
  edited positions/normals/UVs back on the existing topology and skeleton.
  `fit` can place new triangle geometry in a donor **static prop**, within its
  available independent-triangle budget. It does not import an arbitrary new
  skinned character, material or skeleton. Lower LODs/culling need separate work.
- `vicerpf-modloader` commit `5478185b6e320e2b6ce15664bc80a97a20f19008`
  documents newly added loose streamed models plus `.ztyp` archetypes. This
  could register separate armour pieces with new names, retaining the world's
  original props. An in-game run under larp is reported upstream; REZ is untested.
- The existing menu has checked entity attachments, bone access and particles,
  but the Iron Man adapter still needs its own asset/pose/game checks. Standard
  noclip alone does not satisfy this request and will not be relabelled as Iron Man.

Game donor resources and the target rig must come from the user's own install;
no proprietary game files are in this branch. Addon registration, visuals,
animation and performance must be checked in the actual game before delivery.

## Local checks

```
g++ -std=c++17 -Wall -Wextra -Werror -pedantic iron-man/check_core.cpp -o /tmp/mk46-check
/tmp/mk46-check
python -m unittest discover -s iron-man -p 'test_*.py' -v
python iron-man/inspect_suit.py path/to/legitimately-downloaded-suit.glb
```
