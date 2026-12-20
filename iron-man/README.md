# REZ Iron Man — Mark 85 working asset

**Project on hold.** See the [ReZ handoff](HANDOFF.md) for the current
Iron Man checkpoint, pending requirements, Alpha 2 download and full
Genesis optimization history.


The user supplied a rigged Endgame Mark 85 after initially selecting Civil War's
Mark XLVI. Current asset work uses that supplied Mark 85. The shared controller
still has its original `mk46_core.h` filename and namespace.

**Development source and a Blender/glTF asset checkpoint, not an installable
Iron Man mod.** No game-validated flight, weapons or FPS result is claimed.
The released menu/radio packages are separate from this development work.

## Implemented and checked

- Shared engine-independent controller: suit deployment, hover/cruise/boost,
  controlled landing, mask timing, repulsor cooldown, charged unibeam,
  reactor/thermal state and restoration requests on loss of player/rig.
- Asset and rig gates: an ordinary character cannot enter suit mode merely
  because the controller is present. Tuning remains provisional.
- Streaming GLB intake now accepts the user's 186,719,740-byte model without
  loading the entire binary/embedded textures into the JSON parser. It records
  actual asset title, attribution, SHA-256 and joint names. Eleven checks cover
  the intake, including a sparse 130 MiB binary and duplicate chunk rejection.
- A reproducible Blender 4.3.2 preparation recipe for the exact supplied model.
  It retains the original 66 joints, adds an independent faceplate bone and
  binds five named effect origins to palms, chest and boot soles.
- The checked working copy has **160,245 triangles**, reduced from the source's
  639,859. Blender discards six degenerate source triangles on import. Thirteen
  4K textures become 2K in this copy; all original materials are retained. This
  is an asset budget reduction, not proof of equal visual quality or FPS gain.
- Four authored development clips: hover, streamline cruise pose, repulsor aim,
  and a faceplate motion prototype. Cruise needs whole-body orientation from the
  future game adapter. The mask hinge demonstrates independent articulation;
  it is not represented as finished Mark 85 nanotech deployment or a finished
  helmet interior/under-mask face.
- Actual exported binary validation checks inverse binds, every vertex's
  weights and bone indices, triangle bounds, animation key movement and sockets.
  The working export checks 150,797 vertices, 67 joints and all four clips.
- The imported glTF has a non-zero default Hips pose. Preparation preserves it
  and converts the mask pivot from posed coordinates into bone rest coordinates;
  clearing every bone to identity incorrectly shifts the suit by about a metre.
  Metric fit is provisionally 2 m with feet on the ground, pending game fitting.

The original uploaded GLB is read-only and remains unchanged. Source SHA-256:
`56c8e2be80c8ecc1216afd83858d82c92824bc14bf023685b1a8baaf15afc017`.
Generated assets are retained privately as development checkpoints, not in Git.

## Model attribution

Rigged/retextured source: **9A Films / Nihar Arora**, *Iron-Man Mark 85 | Rigged*:
https://sketchfab.com/3d-models/iron-man-mark-85-rigged-dde1085c464d4f8da259fe6669ae4dd2
The source listing credits the original model by **LLIypuk**; that original
listing credits modeling by **Harlow fx**:
https://sketchfab.com/3d-models/iron-man-mark-85-8da781aa74024366844b36444c650d69
Both listings specify CC Attribution; the supplied GLB records CC BY 4.0.
https://creativecommons.org/licenses/by/4.0/
Changes and attribution are recorded beside each generated working asset.

The earlier Mark XLVI candidate was not downloaded:
https://sketchfab.com/3d-models/iron-man-mark-46-ac34a9dfbd5347d0814bff7793a8310b
It is not a dependency of this supplied-model workflow. No Sketchfab account
sign-in is required to work on the user's uploaded file.

## Native game integration still required

The game needs an actual native asset path; placing a `.glb` in `mods` does not
install the armour. The skeleton/bind reference is now available, but native
armour conversion and registration are still unresolved.

`EXPORT_GAME_REFERENCES.cmd` uses Windows PowerShell **5.1**, obtains the
SHA-256-pinned official `vicerpf` 0.6.0 Windows x64 reader, and exports the named
male/female humanoid base fragments plus up to three static donor references
from the user's own game. Its permitted operations are catalogue/find/convert/
read, with output in a new helper folder. No repack/install/loader command runs.
The generated private reference ZIP contains no game EXE, save or credentials.
The bootstrap is checked on Windows. The user's private reference export has
now supplied both decoded, uncompressed RSC8 humanoid fragments and their GLBs.

`game_rig.py` reads these decoded resources without modifying them. It finds
the skeleton by its structure and native root name rather than a fixed file
offset, and validates native bone indices, parent/sibling/descendant records,
stored name hashes and game bone tags, bounded names, and finite transforms.
Every joint in the exported GLB's first skin is cross-checked against the
native bone name and order.

| Private game reference | Native bones | Full GLB joint order |
| --- | ---: | --- |
| `ambient_malebody` | 560 | Verified |
| `ambient_femalebody` | 596 | Verified |

The primary body bone tags match between the references, but native indices
differ (for example, `SKEL_Head` has tag `0x5226`, male index 218 and female
index 220). Binding must resolve the actual target rig, not assume one set of
indices for both. Each reference GLB has only **25 vertices and 32 triangles**:
a placeholder mesh, not a detailed character body or armour fitting surface.
This export contains no detailed static-prop donor models. The parser is a
reference-specific, read-only validator for the decoded RSC8 v0x62 skeleton
layout; it is not a general game resource converter. Its 24 synthetic checks
need no private game files and are included in the Windows/Linux CI workflow.

`bind_mk85.py` now fits a private development copy to the actual native skeleton,
retaining its pelvis origin, complete joint hierarchy and tags. It bakes the
source's evaluated default pose before rebuilding weights by native joint name.
Non-thumb source finger 1 maps to native `Finger11/21/31/41`, bypassing the
extra native metacarpals. The two rigid faceplate pieces are separate meshes
weighted to `SKEL_Head`; a head-local hinge is recorded for a future accessory
conversion, without adding a joint to the native player rig. Five effect
origins are transferred to native palms, chest and feet.

The first per-spine fit visibly folded the chest and hid the reactor. A shared
hip-to-head torso transport preserves the shell and reactor instead. This
deliberately leaves intermediate native pivot offsets (up to about 118 mm at
the collar), requiring animation and art review. A moderate finger-curl check
also found 32 moving edges compressed below half or stretched beyond twice
their original length. Wrist/finger clearance and production skinning remain
unfinished. These checks do not prove a full fist fits without intersections.

The male development export retains 560 native joints, 52 weighted joints and
all 160,245 suit triangles; exactly 1,051 belong to the faceplate pieces.
`check_native_fit.py` reimports the actual GLB in a fresh Blender scene and
checks the native hierarchy, full joint transforms, skin weights, triangle
bounds, rest deformation, native attachment axes and rigid faceplate following
during a head rotation. Both the 560- and 596-joint development fits passed
fresh imports; the current male export also checks all five effect origins,
with palm markers within 1.8 mm of the palm light geometry.
This tests head following, **not independent mask opening**. The original
four clips are not copied between incompatible skeletons. This fitting step
does not write, install or game-test native resources.

### Experimental native geometry writer

`native_import.py` now writes new geometry into a **decoded, uncompressed RSC8
offline study**, preserving the private template's skeleton and identity. This
is not a runtime-compatible model importer or an installable game update.
There are no archive, executable, loader or install operations in this writer.

The writer follows root pointers, clones template structures, appends separate
virtual/physical data, and replaces the root model's geometry and bounds.
The initial `--vertex-layout float` study uses float streams and u16 joint
indices. Weights use largest-remainder quantizing
to a byte sum of 255. Triangle-preserving geometry partitioning and meshlets
support wrapped 16-bit meshlet starts. The separate `native_readback.py`
decoder bounds and validates the actual resulting streams and topology.

The private male study contains all **160,245 triangles**, **151,422 vertices**,
12 geometries and the unchanged 560-joint skeleton in the initial 7,860,816-byte float study. Its
separate Python readback has zero position and UV error and weight error below
1/255. Synthetic tests cover malformed data, joints above 255, preserved
triangle order, split geometry, pointer growth and meshlet rollover.

`upstream-reader/` is an additional read-only cross-check using the SHA-256
pinned decoded-model parser from upstream `model.rs`. It is built separately
on Linux CI and tested with a synthetic 300-bone, joint-299 triangle. It takes
only decoded model bytes; no executable, archive or key handling is compiled.
`verify_native_upstream.py` compares all resulting model streams with the
source GLB. Reader acceptance establishes offline geometry compatibility only.
The built upstream reader also read the actual private male suit study:
all 560 bone names, 12 geometries, 151,422 vertices and 160,245 triangles
matched. Every position, UV, triangle and weighted bone index matched the
source; maximum normal component error was below 9e-8 and byte-weight error
was 0.002864. These are conversion checks, not an in-game rendering result.

The default **donor-packed** path now preserves the actual body declaration:
packed 24/24/16-bit positions, 10-bit normals, byte weights/joints and signed
16-bit UVs. Both decoded body references confirm a second stream-offset table
inside the 128-byte vertex header. The writer relocates its five links while
preserving their low tag bits and source formats, and retains the observed
meshlet header flags. The 52 weighted bones become a sorted stored-name-hash
palette, using the upstream reader's documented model-relative skin mode;
indices above 255 resolve back to their original native bones. No hash
identifiers are guessed or recomputed.

The packed study retains all triangles/vertices in about 4.83 MB. The separate
upstream parser verifies the full topology and weighted bone mapping. Maximum
position error is below 0.000015 m, UV error is 1/16384, normal component error
is below 0.001316, and weight error remains below 1/255. Bounds conservatively
include source positions and float32 dequantization, including cancellation
at tiny positive endpoints. Regression tests reject stale header links,
unresolved palettes, mismatched buffer units and insufficient bounds.

The broader OpenSix reference check additionally identified the declaration's
vertex-count word, matching inline buffer headers, geometry/model bone counts
and meshlet descriptor counts. Packed output now updates those fields, writes
conservative quantized meshlet spheres and enforces descriptor count limits.
The current 4,833,536-byte study checks all **1,461 meshlet spheres** against
decoded vertices. Counts, copied headers and undersized spheres have dedicated
corruption tests. Source and compatibility limits are recorded in
[NATIVE_REFERENCE_FINDINGS.md](NATIVE_REFERENCE_FINDINGS.md).

The palette flags and stream tags still require validation against a real
textured wearable in-game. This path is a more faithful offline encoding,
not a declaration that the resource is runtime compatible.

`stage_native_materials.py` separately preserves the source images and material
metadata for the next conversion stage. The actual suit has 13 unique embedded
2048-square RGB8 PNGs, six materials and 14 texture uses. Staging verifies PNG
container CRCs and byte hashes without recompressing or decoding pixels. It
retains the lights' shared colour/emission image, marks normal and
metallic-roughness uses linear, marks colour/emission uses sRGB, and preserves
the invisible glass alpha and specular extension metadata. It warns when a
shared image has conflicting colour-space roles. The staged 49,697,528 image
bytes remain private. **These are original PNGs, not converted native textures.**

Unresolved fields are recorded explicitly: runtime resource page metadata,
remaining vertex-header fields, buffer descriptors, packed normal high bits,
meshlet high bits and cone/culling behavior, shader/skin declaration compatibility, new model identity,
LODs and collision. The current shader is the template's **untextured** shader;
the suit's native metallic/emissive materials and textures are not converted.
The template's original name is retained, so the output must never replace a
game model. `OFFLINE-ONLY-Mark85.zft` and `DO_NOT_INSTALL.txt` are deliberately
written together. No native runtime rendering or gameplay result is claimed.

The inspected upstream toolchain offers a possible addon route. A finished
runtime-compatible arbitrary-character importer remains outstanding:

- `vicerpf` 0.6.0 is pinned at `8577dd196c24e49135ab8790611a69ed57ecb6da`.
  Existing-model edits keep topology and skeleton. `fit` can put new triangles
  into a donor **static prop** within its independent-triangle budget; it cannot
  directly import this arbitrary skinned character/material/skeleton. Existing
  lower LODs and donor collision/culling need separate work.
- Animation import supports editing a native clip's existing bones/frames.
- `vicerpf-modloader` at `5478185b6e320e2b6ce15664bc80a97a20f19008`
  documents registering new loose streamed models plus `.ztyp` archetypes.
  Separate bone-attached armour with new names could avoid replacing world
  props. The upstream reports in-game addon tests; this path is untested in REZ.
- The menu has entity attachment, guarded bone access and particle helpers.
  Iron Man still needs native armour conversion/registration, retargeting and
  pose playback, collision-aware flight, anchored visual effects, sound, HUD,
  menu integration and an actual game/performance check. **Damage and impact
  features are explicitly on hold.**

Standard noclip and a model rendered over the backbuffer do not satisfy these
native armour/physics requirements. No renderer, shaders, FSR/XeSS or frame
pacing is changed by the asset preparation or reference reader.

## Local checks and preparation

```
g++ -std=c++17 -Wall -Wextra -Werror -pedantic iron-man/check_core.cpp -o /tmp/ironman-check
/tmp/ironman-check
python -m unittest discover -s iron-man -p 'test_*.py' -v
python iron-man/game_rig.py private-reference.zft --expected-glb private-reference.zft.glb
blender -b --factory-startup --python iron-man/prepare_mk85.py -- --input supplied.glb --output fresh-working-folder --preview
python iron-man/check_prepared.py fresh-working-folder/REZ-Mark85-Working.glb
blender -b --factory-startup --python iron-man/check_blender_asset.py -- fresh-working-folder/REZ-Mark85-Working.glb
blender -b --factory-startup --python-exit-code 1 --python iron-man/bind_mk85.py -- --prepared-blend fresh-working-folder/REZ-Mark85-Working.blend --native-reference private-reference.zft --reference-glb private-reference.zft.glb --output fresh-native-rig-folder
blender -b --factory-startup --python-exit-code 1 --python iron-man/check_native_fit.py -- fresh-native-rig-folder/REZ-Mark85-Native-Rig-Study.glb --native-reference private-reference.zft --fit-report fresh-native-rig-folder/native-rig-fit-report.json
python iron-man/native_import.py --glb fresh-native-rig-folder/REZ-Mark85-Native-Rig-Study.glb --decoded-template private-reference.zft --output fresh-offline-study
iron-man/upstream-reader/target/release/rez-upstream-reader fresh-offline-study/OFFLINE-ONLY-Mark85.zft > upstream-reader.json
python iron-man/verify_native_upstream.py --glb fresh-native-rig-folder/REZ-Mark85-Native-Rig-Study.glb --decoded-template private-reference.zft --reader-json upstream-reader.json
python iron-man/stage_native_materials.py fresh-native-rig-folder/REZ-Mark85-Native-Rig-Study.glb --output fresh-material-stage
```

The preparation script requires a fresh output directory. It reports
`game_ready: false` even after all Blender/glTF checks pass.
