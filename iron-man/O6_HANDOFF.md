# Mark 85 native part conversion, December 20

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

## Remaining gates

1. Inspect actual base, high and low .zdd files for drawable layout, material references, page budgets and palette rules. The head may only resolve as .zfid. Do not substitute it for .zdd. Keep missing entries explicit.
2. Map the material groups to compatible donor slots, pack textures and LODs, and verify bounds and bone references in the final decoded dictionaries. Validate kit and manifest before packaging. Never rename raw streams or fragments to .o6ped.
3. Verify registration on the exact ReZ executable. Its DLL and ASI support alone does not establish OpenSix compatibility. Test an isolated copy and reversible character spawn before integrating controller, faceplate, VFX or flight. Defer damage.
