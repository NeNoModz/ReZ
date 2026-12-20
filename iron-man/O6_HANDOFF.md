# ReZ Mark 85 handoff — December 20, 2026

## Genesis V integration

Target the user's ReZ build, not a multiplayer server. Work on feat/rez-iron-man-mk46. The inspected experimental/genesis-v-alpha-2 apps/rez/src/mods.rs loads DLLs and ASIs and delegates ASIs to ViceHook. No direct .o6ped reader was found. Alpha 1 checks rezmk85 and will not activate on a donor with another key.

The candidate path is a reversible vicerpf 0.6.0 mod targeting packs.rpf/packs/base/models/metapeds_s.rpf. Reconstruct RSC8 wrappers for the 22 decoded ZDDs, preserve the verified version words, and test mod check against the actual game before installing. Use the existing ex_dtchdt_m_00 entry in the menu catalogue and util::modelKey. This swaps shared parts, so other characters using those slots could change. Verify the donor outfit actually selects all eight slots. A model swap alone does not prove this. Keep the current ReZ menu, Spotify settings and save backups. Do not mix Alpha 1's ASI with a donor controller.

No live game archives or GPU are available here. Verify loader redirection with mod reads, camera, rig, materials, landing, restore, memory and cold restart. The archive validator, loader compatibility and actual outfit are still unproven. Keep user assets out of GitHub.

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
