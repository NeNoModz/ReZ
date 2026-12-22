# ReZ Mark 85 handoff — December 20, 2026

## Alpha 2.3 • live flight confirmed, procedural pose and material tint diagnostic

The user confirmed sustained flight on Alpha 2.2, but the character tumbles upside down in the falling state and screams. The suit looks mottled, with dark metallic areas. Existing Num keys work. Do not change renderer or Spotify.

The menu now uses verified native ragdoll controls and speech/pain suppression during flight, restores ordinary speech/physics on normal landing and model invalidation, and clears stuck ragdoll tasks at bounded intervals. The bodyshape pose callback is reused only after its original build/signature checks. A stable standing pose is captured before launch, then selected local transforms are overridden with the captured pose and a smoothed visual root lean/bank. This is an experimental procedural pose, not custom limb animation or a validated in-game animation. Flight pose test menu switch permits disabling the visual override on the ground. Stand still for three seconds after equipping. Avoid live plugin reload while flying. The optimized callback rejects non-target skeletons before acquiring a lock.

[Initial Windows integrated menu build](https://github.com/NeNoModz/ReZ/actions/runs/50702846936) passed. [Optimized menu build](https://github.com/NeNoModz/ReZ/actions/runs/50703170904) passed; artifact 17397318215. [Windows PowerShell updater fixture](https://github.com/NeNoModz/ReZ/actions/runs/50703050902) passed. Lift/core regressions passed locally.

COLOR0 copied from the donor is visibly non-white on lower body, faceplate, boots and accessories (e.g. 18 80 00 FF, 1A 80 18 FF); torso and helmet already white. neutral_vertex_tint.py changes only these 12 variant streams to white and keeps byte lengths unchanged. Independent drawable readback is byte-identical for all 12. Actual shader meaning and material result not established; if torso is still wrong, investigate kit tint, secondary UVs, metallic/roughness masks and native material parameters rather than claiming the conversion is complete. Private delivery REZ-Alpha2.3-Flight-Pose-Test.zip (2,033,903 bytes), SHA256 9e8f0cbf0e03f8291c7b81433115ef5322509a44777bf1f8240ce6f7f0c712e0. Menu SHA256 a4316c0f3db392a38407f40ca366eee671060f85e0b4a5b4be372b0580e19548. Disable using Alpha 2.2, extract to existing folder, run APPLY_FLIGHT_POSE_UPDATE.cmd, then Check/Enable. Live testing remains required. 

## Alpha 2.2 • flight and material diagnostic

The user's live test showed that the model registered and appeared in game, but the shading was visibly wrong. Takeoff lifted briefly and then dropped. F7, J and K conflicted with their existing controls.

[Windows menu build and flight-assist check](https://github.com/NeNoModz/ReZ/actions/runs/50699962928) passed. New bindings with Num Lock on: Num 7 takeoff/land, Num 1 pulse, Num 3 charge; menu launch closes F2. Longer bounded lift assistance, ground contact gating and vertical hover feedback were checked at 30, 60 and 144 Hz in a simplified integrator; actual ped physics still need live testing.

The texture binding diagnostic confirmed 18 embedded diffuse maps, zero embedded bump or specular maps. The material experiment rebinds the existing input normal maps at corresponding atlas coordinates and uses a neutral specular map to isolate donor texture interference. It does not establish metallic, roughness, emissive or kit tint semantics. All 18 visible resources passed direct drawable readback with unchanged triangle counts and full physical compression roundtrips locally. Four hidden resources are unchanged. [The PowerShell update fixture](https://github.com/NeNoModz/ReZ/actions/runs/50700639380) passed after fixing Windows PowerShell 5 array parsing.

Private delivery REZ-Alpha2.2-Flight-Material-Test.zip SHA256 8ae78f6f764b279a6a79135c0b573a7ad46206a5591c37c9a0afeaac826c9af1. Run the OLD Disable first, extract into Alpha 2.1, run APPLY_UPDATE.cmd, rerun Check and Enable. Original files backed up by updater. The ZIP only updates the menu, material bindings and appended maps. No new game resources are published on GitHub. Do not claim finished visual fidelity or flight until the user's next live test.

## Alpha 2.1 • archive writer fix

Extract REZ-Mark85-Alpha2.1-Fix.zip over the existing Alpha 2 folder next to Suit and payload.sha256. Replace REZ85.ps1 and rerun 1_CHECK.cmd. Confirm the Alpha 2.1 banner and archive check pass before 2_ENABLE.cmd. If this fails, collect Check.log. The patch retains the installed tool for stock reads and uses a hash-pinned Windows writer for check, install and uninstall. Enable reads every rebuilt loose resource back with the stock reader before copying the menu. Use Disable after a failed install if a backup was created.

[Windows build](https://github.com/NeNoModz/ReZ/actions/runs/50695572576) passed startup and split tests. [Harness](https://github.com/NeNoModz/ReZ/actions/runs/50695279328) compressed and reconstructed all 22 replacements locally byte-for-byte using the exported source locations and format 2. Direct upstream parsing found one drawable in each original and replacement without modifying the model root. [Installer checks](https://github.com/NeNoModz/ReZ/actions/runs/50695840667) passed. Full game archive check, real deployment and outfit behavior still require the user's machine. The first development Windows build overflowed its default stack. Use the successful build with the larger stack and the hash in REZ85.ps1. Update the pinned hash after any rebuild.

## Alpha 2 • Genesis V • base package

Use branch feat/rez-iron-man-mk46. Private deliverable REZ-Mark85-Alpha2.zip, SHA-256 d75d58069ad7d68820894fc15a1d88b61991c0aba2227074fdddeeba1e6e4adc. Keep user-supplied models, game data, paths and the private ZIP off GitHub. This supersedes the OpenSix and standalone ASI instructions below. No multiplayer server is involved.

[Integrated menu build](https://github.com/NeNoModz/ReZ/actions/runs/50693740749) succeeded. integrate85.py inserts mark85.inl into the patched Spotify-enabled ReZ menu. The result is BogdyMenu.asi, not a separate REZ85.asi. F2 > Iron Man | Mark 85 uses the existing character change and restore paths plus util::modelKey("ex_dtchdt_m_00"). Flight is gated on the selected player and model. F7 launches or lands, WASD moves, Space rises, Ctrl descends, Shift boosts. J and K light effects only. No damage, faceplate motion, deployment animation or new launcher UI. Existing launcher Mods selection controls the menu.

The Genesis V alpha 2 mods.rs and user log confirm ViceHook loading. The launcher sync_into copies the shared menu from %LOCALAPPDATA%/ReZ/mods/menu-bogdy to the selected version every launch. REZ85.ps1 backs up both copies under %LOCALAPPDATA%/ReZ/Mark85-backup. Other versions using this shared menu are affected while enabled. Disable before changing versions. Keep the extracted folder. The engine, shaders, radio plugin and launcher executable are unchanged.

For reproduction, take the Alpha 1 o6_pack.py output, prepend each original donor's first 8 bytes and the manifest flags as little-endian u64 to the decoded part bytes. Stage under Suit/packs.rpf/packs/base/models/metapeds_s.rpf. templates.json is the private parts.json. payload.sha256 covers all 22 ZDDs, templates.json and the menu. vicerpf 0.6.0 mod init and mod zip enumerated 22 files offline with a test build label. The installer generates the real manifest from the game. [Windows PowerShell test](https://github.com/NeNoModz/ReZ/actions/runs/50694346695) parsed the script and exercised backup/restore with fixture files, including preservation of a newer menu. [Foundation checks](https://github.com/NeNoModz/ReZ/actions/runs/50694346697).

## Original Alpha 2 failure before the patch

The user's Alpha 2 Check.log reached vicerpf mod check after template verification. All 22 entries failed with two errors each. The reader saw zero drawables where it expected one, and the physical-block writer requires the original payload length. Compared every logged old length against the source export. All are exactly the donor size minus the 16-byte RSC8 header. All 22 proposed lengths equal our full wrapped files, and all remain too large after removing 16 bytes. Do not truncate, skip checks or rerun Alpha 2 unchanged. No installation occurred.



## Alpha 1 update

The private 22-entry export is now available. The older progress notes below describe previous checkpoints. From the private work directory run o6_pack.py with the skeleton and fitted GLB as arguments. It expects o6-textures, native-import-tools and the sibling upload directory. The private rezmk85.o6ped passed all 22 dictionary readbacks, embedded albedo checks, size flags and ZIP CRC. Facial templates reserve 43 named joints. No game assets belong in Git.

[Windows ASI build and core tests](https://github.com/NeNoModz/ReZ/actions/runs/50692839243) passed. Next verify OpenSix registration on the actual runtime, then player model keys and F6 activation before flight. ReZ support remains unconfirmed. Do not install a proxy over the existing loader. Test with an isolated save. F7 toggles flight, J and K are light effects only. Check memory before extending this build. Geometry repeats across LODs and the pack expands to 410,698,089 bytes. Prioritize real LODs and material compression. Faceplate motion and weapon gameplay remain open.


Work on feat/rez-iron-man-mk46. Use the supplied fitted Mark 85. Keep raw models, game resources and generated sidecars private. No public character pack assets are needed to run these steps.

[Windows part exporter](https://github.com/NeNoModz/ReZ/actions/runs/50690823429/artifacts/17392302093) passed the [Windows and Linux checks](https://github.com/NeNoModz/ReZ/actions/runs/50690823429). The Windows test exercised the pinned reader bootstrap and a synthetic partial result (14/22). No user game archive was mounted on CI. Extract the ZIP outside the game and run EXPORT_SUIT_PARTS.cmd with the game closed. Review parts.json before using any output. The old export has the male skeleton but lacks the donor part dictionaries.

## Reproduce offline

From iron-man with Python 3.11+, NumPy and Pillow, use the fitted GLB and the user's decoded male base fragment. Use new output directories.

```sh
python o6_textures.py REZ-Mark85-Native-Rig-Study.glb --output o6-textures
python o6_parts.py REZ-Mark85-Native-Rig-Study.glb ambient_malebody.zft o6-parts --textures o6-textures
python -m unittest discover -s . -p 'test_*.py'
```

The fitted GLB SHA-256 is 7cc5ecacb2ae344124a71c4a1a8fbe1e4493eba04c7a78e89840a3828172b42e. The temporary fragment per group is reopened and decoded independently before writing geometry streams. A material group is not an anatomical slot.

| Material | Vertices | Triangles | Local bones |
| --- | ---: | ---: | ---: |
| Gold | 10,937 | 13,643 | 35 |
| Lights | 10,092 | 4,413 | 22 |
| Reactor | 35,624 | 31,042 | 3 |
| Red | 30,489 | 37,509 | 52 |
| Glass | 280 | 336 | 3 |
| Silver | 64,000 | 73,302 | 52 |

All 160,245 triangles survived, with 52 distinct weighted bones and maximum per-axis position error under 0.015 mm. Six BGRA color maps validated. Eleven additional maps are for review only. Confirm glass alpha and native material channels before relying on them.

## Actual donor validation and first color study

The user supplied the complete 155240 export. All 22 RSC8 version 0xb1 dictionaries passed size, ZIP integrity and SHA-256 checks. The head is present as a dictionary. No further export is needed at this stage.

Run these offline after the steps above with the pinned reader, fitted GLB, decoded male reference and unchanged archive. Supply the local vicerpf 0.6.0 CLI for texture name lookup. Keep these results outside the game.

```sh
python o6_dictionary.py REZ-Mark85-Native-Rig-Study.glb ambient_malebody.zft REZ-Mark85-Parts-20261220-155240.zip rez-upstream-reader zdd-verified
python o6_diffuse.py zdd-verified o6-textures vicerpf zdd-color
```

Six provisional material slots produced 18 dictionary studies, each set using all 160,245 suit triangles. Primary dictionaries have two LODs and the hi/lo variants have one each. All 24 model layouts passed readback including ordered indices, UVs, weighted joint hashes, position tolerance and normal direction (worst deviation under 0.94 degrees against fitted GLB). The independent decoder uses an in-memory root adapter on a temporary copy. This checks geometry only, not game acceptance. Rechecked all 18 after embedding the color data. All six BGRA maps were tiled and decoded byte-for-byte. Geometry CI passed on [Linux and Windows](https://github.com/NeNoModz/ReZ/actions/runs/50691672047). 91 tests including texture tiling passed locally.

## Remaining gates

1. The conversion tests a material per slot. Make anatomical assignments, hide or replace head and eyes, and check joint transforms, bounds, silhouette and clipping during animation. Do not leave the placeholder slot mapping in a release.
2. Generate simplified LODs, real mip chains and appropriate texture compression. Full geometry repeats at all distances and the current single-level color studies retain original buffers. Check page budgets, auxiliary channels, meshlet cones, glass alpha, specular and emissive lighting. The files are deliberately named .study. Do not install or rename them.
3. Validate registration, kit, texture metadata, dictionary names and manifest against OpenSix before preparing an installable pack. Confirm loader support on ReZ with reversible offline spawn. Then integrate controller, faceplate, flight and VFX. Defer damage.
