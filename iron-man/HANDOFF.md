# ReZ handoff

## Genesis II Alpha 2

- Branch `feat/genesis-ii-alpha-2`, engine worktree `/workspace/work/ReZ`.
- Package revision `401bb91` includes the committed geometry-index cleanup,
  opt-in Radeon loop-tail duplication and RX 6000 descriptor fixes for decals
  and indirect lighting. The Actions run builds and packages the test archive
  without creating a release.
  [Actions run](https://github.com/NeNoModz/ReZ/actions/runs/50556944196).
  The build passed and the [test archive](https://github.com/NeNoModz/ReZ/actions/runs/50556944196/artifacts/17337509333) is available.
- The older tested Alpha 2 was `7a2ef65`. The user reported higher native FPS
  in heavy scenes and one small hitch while driving on an RX 7800 XT. Treat
  this as qualitative feedback. RDNA 2 gameplay is still unverified.
- 112 targeted shader tests passed in each of the local default and diagnostics
  builds at `401bb91`, with two skipped in each. The baseline lock passed.
- Test side by side. Duplicate a clean Genesis I version folder, extract the
  inner test ZIP into the copy and select the copy in ReZ. Leave the old test
  build available for comparison. The loop-tail switch
  `REZ_GENESIS_LOOP_TAILS=1` is a separate A/B experiment and has its own
  shader cache key. The RDNA 2 workaround is automatic for discrete RX 6000
  and targets two programs.
- Acceptance requires repeatably better native FPS and lows at matched
  settings. Preserve resolution, ray counts, traversal limits, draw distance,
  visual quality, XeSS, FSR and frame generation. Frame capture procedure
  and analyzer are in `docs/GENESIS_II_ALPHA_2.md` and
  `tools/genesis_frame_compare.py`.

## Genesis optimization history

| Scope | Completed work | Availability |
|---|---|---|
| Genesis I `ff1c7b2`, `6ffa2ad` | Dependency-aware queue scheduling, indexed dependency cuts, per-list input binding, adaptive heap headroom, frame pacing, cheaper submission footprint construction and skipping covered queue work | Genesis I baseline and inherited by Alpha 2 |
| Alpha 1 `a9c7f0f` | Wave32 vote and lane-count simplification, bounded shadow coordinates, arithmetic sample lookup, half conversion cleanup, grouped raw buffer reads, packed water masks and water lighting early exits | 56 AMD replacement sources plus 20 uncapped variants, integrated into Alpha 2. The standalone Alpha 1 ZIP remains on hold after a Defender alert. |
| Alpha 2 `17c5587` | Fold saturated low-bit-prefix population counts to unsigned minimum | Translator opt-in via `REZ_GENESIS_PREFIX=1` |
| Alpha 2 `bfd61a5`, `9ae9ed6` | Replace paired population counts tested against zero with a bitwise OR zero test | Built into eight replacement variants. Translator opt-in via `REZ_GENESIS_EMPTY_MASK=1`. |
| Alpha 2 `fd4a15f` | Shorten exact round-to-nearest-even conversion for half subnormals in 256 ray-candidate tests across 20 shaders | Built into staged replacements. Translator opt-in via `REZ_GENESIS_HALF_ROUND=1`. |
| Alpha 2 `da10133` | Share the committed geometry-index value between the console register and diagnostics | In the translator. Runtime gains are unmeasured. |
| Alpha 2 `ae623c4` | Adapt VODKA RDNA loop-tail duplication with a size budget and protection for ray-query operations | Translator opt-in via `REZ_GENESIS_LOOP_TAILS=1`. |
| Alpha 2 `401bb91` | Keep per-lane descriptor indices for decals and indirect lighting on discrete RX 6000 | Automatic on applicable RDNA 2 devices. Hardware validation is pending. |

Each experimental translator option is off by default and participates
in cache identity. The 20 half-rounding shader candidates passed DXIL
validation and used 1,792 fewer SSA definitions, with unchanged peak
liveness at `Proceed()`. The exhaustive rounding test matched all
4,294,967,296 binary32 bit patterns. The latest packaging run passed
107 tests, skipped two and verified all 76 shader outputs. The current
workflow has no explicit Defender scan.

The candidate-instance-ID reuse experiment was dropped after DXC kept
the same number of reads and added branches. Larger ray-tracing
acceleration-structure, VRAM residency, streaming and async compute
changes remain open. Use `REZ_CARD_TIMES=1` and
`tools/genesis_timings.py` to find the most expensive passes before
changing those systems.

## Iron Man — on hold

The user paused this project. The model, textures, calibration charts and
offline studies have been prepared. Resume when the user requests it.
The next inputs are a supported model loader and decoded copies of the
torso normal and specular maps. No playable suit has been published.


- Remote branch `feat/rez-iron-man-mk46` has the updated probe at `7275a11`.
  Worktree `/workspace/work/iron-probe-fix` also has local commit `2e25315`
  for offline DDS staging. The code is under `iron-man/`.
- The first probe loaded but did not write a report. The revision starts its
  worker at DLL attach and records startup and report-write results. The
  Windows mock loader test passed and the user returned a real probe v2
  report. All three samples completed. ViceHook, BogdyMenu and the probe were
  loaded. `vicerpf_mods.dll` was absent in every sample. The probe made no
  suit or asset changes. Retesting the same loader configuration adds no new
  evidence.
- The candidate third-party loader changes archive signature verification.
  A supported model registration path that preserves signature checks is
  still required. Keep the offline model out of the live mods directory.
- Existing tools cover rig inspection, binding, native geometry encoding
  studies, independent geometry readback and offline material staging.
  `stage_dds.py` adds lossless RGBA8 DDS staging with separate linear and sRGB
  formats for shared images. It requires Pillow. The DDS stage now creates a full mip chain and filters sRGB color in linear
  DDS staging validates and records the linear byte range of each mip.
  light. Optional BC3 DDS compression is tested. Native tiling, material binding and runtime resource
  metadata still need work.
- 41 native and seven material staging tests passed in the current workspace.
  No private suit GLB or native template was present here to rerun an actual
  asset conversion. Obtain those inputs privately when needed. Read
  `iron-man/README.md` and `iron-man/NATIVE_REFERENCE_FINDINGS.md` for
  donor format evidence, unresolved fields and commands.
- There is no playable suit package yet. Native loading and rendering need to
  be proven before completing gameplay, HUD and FX integration.

The DDS command accepts the source GLB directly and removes its temporary
PNG staging folder. The end-to-end test uses a synthetic GLB and checks
material retention, the source digest, the BC3 mip layout and no-overwrite
behavior. To continue with the actual suit, restore the original Mark 85
GLB and native wearable reference privately. Use those references to
verify tiling and material bindings before any runtime test.

## Reattached suit checkpoint

All seven RAR volumes were restored. The extracted GLB at
`/workspace/work/mk85-input/source/iron-man_mark_85__rigged.glb` matches
the original SHA-256 in the README. Blender 4.3.2 rebuilt the working
copy at `/workspace/work/mk85-prepared`. Binary validation checked
150,805 vertices, 160,243 triangles, 67 joints, four animations and five
effect sockets. The Blender and GLB files are offline development assets.

The BC3 texture stage at `/workspace/work/mk85-bc3` contains 13 textures
and the material manifest. Every mip was validated and decoded. See
`validation.json` for the hashes. Native wearable references are still
missing from this workspace. Runtime binding and supported loading
remain pending. Keep these assets out of the live mods directory.

## Wearable reference recovered

The public archive matches the SHA-256 in
`iron-man/NATIVE_REFERENCE_FINDINGS.md`. The matching decoded torso
`sc_slow_demon_bodyuppergen_mr1_000_o_full.zdd` and its BGRA diffuse
sidecar are staged privately in `/workspace/work/mk85-reference`.
This pair provides the native material and tiled-pixel reference and
its corresponding linear image. No installer or loader was run.

## Verified offline BC3 tiling

The recovered torso's texture descriptor at virtual offset `0x11f8`
describes 2048 by 2048 BC3 sRGB, swizzle mode 5 and ten mips. ReZ's
`rez-formats/src/texture.rs` computes exactly 5,595,136 bytes for that
surface, starting at physical offset zero. The top mip starts at
1,400,832. Decoding the detiled top mip and comparing it with the
BGRA sidecar gave RGB mean absolute errors of 9.12, 8.37 and 8.25 on
the 0–255 scale. Reading that same mip in row order gave errors of
54.12, 46.33 and 45.96. The residual differences after detiling mean
this comparison is evidence for the layout, with no claim of pixel parity.

All 13 suit textures and their 156 mip levels round-tripped byte for
byte through ReZ's mode 5 tiling. Private outputs are in
`/workspace/work/mk85-tiled-bc3`. They are raw surface payloads with
a manifest. The wearable's material references establish a diffuse
slot only for the checked pairing. The suit's normal, metallic,
roughness, emissive and alpha bindings still need compatible native
shader references. Runtime resource metadata and supported model
registration remain open.

The pinned torso material audit records seven texture parameter slots
for shader hash `0x7574b09b`. Known names are `DiffuseTex` at 0,
`SpecularTex` at 3 and `BumpTex` at 5. The other four hashes are
recorded without semantic labels. The presence of a slot does not
establish the target texture packing or a binding for the suit. The
upstream reader documents the three names. Use
`audit_wearable_materials.py` to reproduce the inventory with the
verified torso. Output lives privately beside the reference.

## Diffuse-only native material study

`study_diffuse_binding.py` placed the first ten BC3 sRGB mips of each
of the five textured suit materials into separate offline copies of the
verified wearable donor. It checked that only the embedded diffuse
surface bytes changed and that detiling those exact bytes reproduced
the original BC3 blocks. Outputs and hashes are private in
`/workspace/work/mk85-diffuse-study`. The donor geometry and existing
material parameters remain in these studies. Color factors are not baked
and the glass has no base-color texture. This checks diffuse storage
only and does not bind the new suit mesh or validate runtime loading.

The torso audit now traces the texture records. Diffuse slot 0 matches
the embedded texture by name hash. Specular slot 3 references external
texture `0xa33cab4a9b77e1f6`. Normal slot 5 references external texture
`0x8c961e1ffef172db`. The pack provides the diffuse sidecar for this
torso, so the external maps cannot be inspected from it. Slots 1 and 2
have null pointers and slot 4 names the documented no-texture sentinel.
Next, inspect decoded copies of the two external textures to establish
formats. Use shader inputs or rendering evidence to verify channels.

The original OpenSix pack exposes six diffuse sidecars and no explicitly
named normal or specular sidecar. The public Spider-Man Civil War pack
(download 26) and Superman MKvsDC pack (download 24) contained five
additional `.o6ped` variants. All 14 of their texture sidecars were
named as diffuse/base-color maps. This checks the public sidecars and
does not prove those shaders never reference native normal/specular data.
The strongest remaining evidence would be a decoded export of the
torso's two external textures or a wearable that embeds them. Work only
with exported data and preserve the game's archive signature checks.

The second wearable search inspected four additional OpenSix variants
from Hatsune Miku, CJ and Luffy. Their 23 sidecars had no labeled normal
or specular map. Twenty-two names indicated diffuse maps. The unlabeled CJ
sidecar had broad RGB variation and fully opaque alpha. Its channel use
is unverified. The alternate Spider-Man download was a gameplay mod,
not a wearable pack. No installer was run.

The pinned vicerpf `docs/FORMAT.md` (Models, ped textures) documents
clothing shaders with `SpecularTex`, `BumpTex`, `0x739E3D0D` and a
separate BC4 material ID slot at `0x8ADB8480`. The torso uses
`0x739E3D0D` in slot 6. These are separate hashes, so the documented
BC4 material ID example does not identify torso slot 6 or justify
routing glTF metallic/roughness into it.

Original calibration charts are generated by
`make_material_calibration.py`. The verified PNG and linear DDS charts
are in `/workspace/work/mk85-material-calibration`. One varies tangent
normal directions and one isolates RGB and alpha. Every patch's center
texel survived DDS encoding and decoding unchanged. The charts are
offline fixtures that can distinguish channel use in a supported
shader test. They do not replace the missing native reference or prove
a game binding.

The latest local helper, `collect_texture_references.py` at `4bd1fa8`,
collects the two already-decoded DDS references by ID. It does not
export textures from game archives. The working Iron Man tools beyond
the probe are on local branch `work/iron-man-handoff`. This docs-only
branch does not publish those tools or the private model checkpoints.
