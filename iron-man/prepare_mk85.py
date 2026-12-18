"""Blender 4.3+: prepare the supplied CC BY Mark 85 as an animated WORKING asset.

blender -b --factory-startup --python prepare_mk85.py -- --input suit.glb --output prepared
The original is read-only. Output is glTF development data, NOT a GTA resource.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from inspect_suit import inspect

BASE_POSE = {}

def digest(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def canon(name):
    import re
    return re.sub(r"_\d+$", "", name.rsplit(":", 1)[-1])


def triangle_count(meshes):
    return sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in meshes)


def bounds(meshes):
    # glTF-imported skinned objects can expose stale bound_box values until a
    # later dependency-graph evaluation. Use actual evaluated vertices here.
    graph = bpy.context.evaluated_depsgraph_get()
    points = []
    for obj in meshes:
        evaluated = obj.evaluated_get(graph)
        points += [evaluated.matrix_world @ v.co for v in evaluated.data.vertices]
    return (Vector(tuple(min(p[i] for p in points) for i in range(3))),
            Vector(tuple(max(p[i] for p in points) for i in range(3))))


def select_only(objects, active=None):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = active or objects[0]


def add_faceplate(arm, meshes, bones):
    """This asset's gold, head-weighted front is the mask; eyes follow it.

    Do not select every head-weighted light: the original also has rear lights.
    No skin/face underneath is fabricated. The open helmet interior is unfinished.
    """
    head = bones["Head"]
    gold = [o for o in meshes if any(s.material and s.material.name == "Gold_Part" for s in o.material_slots)]
    selected = {}
    for obj in gold:
        group = obj.vertex_groups.get(head)
        ids = [v.index for v in obj.data.vertices if group and
               any(g.group == group.index and g.weight > .9 for g in v.groups)]
        if ids:
            selected[obj] = ids
    if not selected:
        raise ValueError("Expected the supplied model's head-weighted gold faceplate")
    points = [o.evaluated_get(bpy.context.evaluated_depsgraph_get()).matrix_world @ o.evaluated_get(bpy.context.evaluated_depsgraph_get()).data.vertices[i].co for o, ids in selected.items() for i in ids]
    lo = Vector(tuple(min(p[i] for p in points) for i in range(3)))
    hi = Vector(tuple(max(p[i] for p in points) for i in range(3)))
    for obj in meshes:
        if not any(s.material and s.material.name in ("Lights", "Glass") for s in obj.material_slots):
            continue
        group = obj.vertex_groups.get(head)
        ids = []
        for vertex in obj.data.vertices:
            evaluated = obj.evaluated_get(bpy.context.evaluated_depsgraph_get())
            p = evaluated.matrix_world @ evaluated.data.vertices[vertex.index].co
            if group and any(g.group == group.index and g.weight > .9 for g in vertex.groups):
                if all(lo[i] - 1e-6 <= p[i] <= hi[i] + 1e-6 for i in range(3)):
                    ids.append(vertex.index)
        if ids:
            selected[obj] = ids
    hinge = Vector(((lo.x + hi.x) / 2, hi.y, hi.z))
    # The imported glTF has a non-zero default Hips translation. New edit bones
    # need REST coordinates, not the already posed world coordinates.
    to_rest = (arm.data.bones[head].matrix_local @ arm.pose.bones[head].matrix.inverted()
               @ arm.matrix_world.inverted())
    select_only([arm])
    bpy.ops.object.mode_set(mode="EDIT")
    plate = arm.data.edit_bones.new("REZ_Faceplate")
    plate.head = to_rest @ hinge
    plate.tail = to_rest @ (hinge + Vector((0, 0, .04)))
    plate.parent = arm.data.edit_bones[head]
    bpy.ops.object.mode_set(mode="OBJECT")
    for obj, ids in selected.items():
        for group in list(obj.vertex_groups):
            group.remove(ids)
        obj.vertex_groups.new(name="REZ_Faceplate").add(ids, 1, "REPLACE")
    return {"bone": "REZ_Faceplate", "vertices_before_simplification": sum(map(len, selected.values())),
            "hinge_world_m": list(hinge), "interior_face_complete": False}


def direct_bone(arm, bone_name, world_direction):
    """Aim a bone in world space without inventing bone roll or a GTA bind pose."""
    bpy.context.view_layer.update()
    bone = arm.pose.bones[bone_name]
    matrix = arm.matrix_world @ bone.matrix
    direction = (arm.matrix_world @ bone.tail - arm.matrix_world @ bone.head).normalized()
    rotation = direction.rotation_difference(Vector(world_direction).normalized())
    matrix = Matrix.LocRotScale(matrix.translation, rotation @ matrix.to_quaternion(), matrix.to_scale())
    bone.matrix = arm.matrix_world.inverted() @ matrix
    bpy.context.view_layer.update()


def reset_pose(arm):
    for bone in arm.pose.bones:
        bone.rotation_mode = "QUATERNION"
        # Identity is NOT this asset's imported default pose. Clearing the Hips
        # translation drops the whole body by a metre after metric scaling.
        bone.matrix_basis = BASE_POSE.get(bone.name, Matrix.Identity(4)).copy()
    bpy.context.view_layer.update()


def add_sockets(arm, meshes, names):
    """Bind effect origins to actual weighted mesh regions, not screen overlays."""
    specifications = [("Palm_L", "LeftHand", "Lights"), ("Palm_R", "RightHand", "Lights"),
                      ("Chest", "Spine2", "Arc_Reactor"), ("Boot_L", "LeftFoot", None),
                      ("Boot_R", "RightFoot", None)]
    sockets = []
    for label, semantic, material in specifications:
        bone_name = names[semantic]
        points = []
        for obj in meshes:
            if material and not any(s.material and s.material.name == material for s in obj.material_slots):
                continue
            group = obj.vertex_groups.get(bone_name)
            if group:
                evaluated = obj.evaluated_get(bpy.context.evaluated_depsgraph_get())
                points += [evaluated.matrix_world @ evaluated.data.vertices[v.index].co for v in obj.data.vertices
                           if any(g.group == group.index and g.weight > .75 for g in v.groups)]
        if not points:
            raise ValueError("Could not locate weighted effect origin: " + label)
        lo = Vector(tuple(min(p[i] for p in points) for i in range(3)))
        hi = Vector(tuple(max(p[i] for p in points) for i in range(3)))
        center = (lo + hi) * .5
        if label.startswith("Boot"):
            center.z = lo.z
        marker = bpy.data.objects.new("REZ_Socket_" + label, None)
        bpy.context.scene.collection.objects.link(marker)
        marker.parent, marker.parent_type, marker.parent_bone = arm, "BONE", bone_name
        marker.empty_display_size = .025
        bpy.context.view_layer.update()
        parent = arm.matrix_world @ arm.pose.bones[bone_name].matrix
        parent = parent @ Matrix.Translation((0, arm.data.bones[bone_name].length, 0))
        marker.matrix_parent_inverse = parent.inverted()
        marker.matrix_basis = Matrix.Translation(center)
        marker["rez_effect_origin"] = label
        marker["rez_game_calibrated"] = False
        bpy.context.view_layer.update()
        actual = marker.evaluated_get(bpy.context.evaluated_depsgraph_get()).matrix_world.translation
        if (actual - center).length > .001:
            raise ValueError("Bone socket moved while parenting: " + label)
        sockets.append({"name": marker.name, "source_bone": bone_name,
                        "rest_world_m": list(center), "game_calibrated": False})
    return sockets


def set_pose(arm, names, pose, breath=0):
    reset_pose(arm)
    if pose in ("hover", "cruise", "repulsor"):
        for side, sign in (("Left", 1), ("Right", -1)):
            direct_bone(arm, names[side + "Arm"], (sign * .18, .05, -1))
            direct_bone(arm, names[side + "ForeArm"], (sign * .12, -.03, -1))
            direct_bone(arm, names[side + "Hand"], (sign * .1, -.05, -1))
            direct_bone(arm, names[side + "UpLeg"], (sign * .055, .02 + breath, -1))
            direct_bone(arm, names[side + "Leg"], (sign * .025, .02, -1))
            direct_bone(arm, names[side + "Foot"], (0, -.45, -.9))
    if pose == "cruise":
        # The game adapter must orient the whole suit to the flight direction.
        # This clip is the local streamline pose, not an in-game flight claim.
        for side, sign in (("Left", 1), ("Right", -1)):
            direct_bone(arm, names[side + "Arm"], (sign * .12, .15, -1))
            direct_bone(arm, names[side + "ForeArm"], (sign * .08, .12, -1))
    if pose == "repulsor":
        direct_bone(arm, names["RightArm"], (-.07, -1, .05))
        direct_bone(arm, names["RightForeArm"], (0, -1, .02))
        direct_bone(arm, names["RightHand"], (0, -.08, 1))
    if pose == "faceplate":
        bone = arm.pose.bones["REZ_Faceplate"]
        # The new bone's local Y points up; local X is the lateral hinge axis.
        bone.rotation_quaternion = Quaternion((1, 0, 0), math.radians(-110))
    bpy.context.view_layer.update()


def make_actions(arm, names):
    actions = []
    arm.animation_data_create()
    for label, pose in (("REZ_Hover", "hover"), ("REZ_Cruise", "cruise"),
                        ("REZ_Repulsor_Aim", "repulsor"), ("REZ_Faceplate_Open", "faceplate")):
        action = bpy.data.actions.new(label)
        arm.animation_data.action = action
        for frame in (1, 13, 25):
            bpy.context.scene.frame_set(frame)
            if pose == "faceplate" and frame == 1:
                reset_pose(arm)
            else:
                set_pose(arm, names, pose, .025 if frame == 13 else 0)
            for bone in arm.pose.bones:
                bone.keyframe_insert("rotation_quaternion", frame=frame, group=bone.name)
                bone.keyframe_insert("location", frame=frame, group=bone.name)
        track = arm.animation_data.nla_tracks.new()
        track.name = label
        track.strips.new(label, 1, action)
        track.mute = True
        actions.append(action)
    arm.animation_data.action = None
    reset_pose(arm)
    return actions


def render_preview(arm, names, meshes, path):
    scene = bpy.context.scene
    lo, hi = bounds(meshes)
    height = hi.z - lo.z
    center = (lo + hi) * .5
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 32
    scene.cycles.use_denoising = False  # CPU build may not contain OpenImageDenoise.
    scene.render.resolution_x, scene.render.resolution_y = 760, 940
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    world = bpy.data.worlds.new("REZ_Studio")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (.06, .065, .09, 1)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = .7
    for label, offset, power in (("Key", (1, -2, 2), 450), ("Fill", (-2, -1, 1), 300), ("Rim", (0, 2, 2), 600)):
        data = bpy.data.lights.new(label, "AREA")
        data.energy, data.size = power, height * 1.5
        light = bpy.data.objects.new(label, data)
        scene.collection.objects.link(light)
        light.location = center + Vector(offset) * height
        light.rotation_euler = (center - light.location).to_track_quat("-Z", "Y").to_euler()
    camera = bpy.data.objects.new("REZ_Preview", bpy.data.cameras.new("REZ_Preview"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.location = center + Vector((.5, -2, .1)) * height
    camera.rotation_euler = (center - camera.location).to_track_quat("-Z", "Y").to_euler()
    camera.data.type, camera.data.ortho_scale = "ORTHO", height * 1.15
    camera.data.clip_start, camera.data.clip_end = .01, 100
    # Preview is explicitly the actual rig in Blender; game graphics are not represented.
    for suffix, pose in (("repulsor", "repulsor"), ("faceplate", "faceplate")):
        set_pose(arm, names, pose)
        scene.render.filepath = str(path / ("mk85-" + suffix + "-blender.png"))
        bpy.ops.render.render(write_still=True)
    reset_pose(arm)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--triangles", type=int, default=160000)
    parser.add_argument("--texture-size", type=int, choices=(1024, 2048, 4096), default=2048)
    parser.add_argument("--preview", action="store_true")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    if not 10000 <= args.triangles <= 700000:
        parser.error("Working triangle budget must be 10000..700000")
    source = args.input.resolve()
    report = inspect(source)
    if report.get("asset_title") != "Iron-Man Mark 85 | Rigged":
        raise ValueError("This recipe is specific to the user's supplied Mark 85")
    output = args.output.resolve()
    if output.exists():
        raise ValueError("Choose a new output directory; existing work is never overwritten")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(source))
    bpy.context.view_layer.update()
    arms = [o for o in bpy.context.scene.objects if o.type == "ARMATURE"]
    if len(arms) != 1:
        raise ValueError("Expected one source armature")
    arm = arms[0]
    BASE_POSE.clear()
    BASE_POSE.update({b.name: b.matrix_basis.copy() for b in arm.pose.bones})
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH" and o.find_armature() == arm]
    # Blender's glTF bone-display widget is not part of the model or its bounds.
    for obj in bpy.context.scene.objects:
        if obj.type == "MESH" and obj not in meshes:
            obj.hide_render = True
    names = {canon(b.name): b.name for b in arm.data.bones}
    required = ("Head", "Hips", "Spine2", "LeftArm", "RightArm", "LeftForeArm", "RightForeArm",
                "LeftHand", "RightHand", "LeftUpLeg", "RightUpLeg", "LeftLeg", "RightLeg", "LeftFoot", "RightFoot")
    if any(n not in names for n in required):
        raise ValueError("Required source rig joints missing")
    lo, hi = bounds(meshes)
    factor = 2 / (hi.z - lo.z)
    root = bpy.data.objects.new("REZ_Mark85", None)
    bpy.context.scene.collection.objects.link(root)
    roots = set()
    for obj in [arm] + meshes:
        while obj.parent:
            obj = obj.parent
        roots.add(obj)
    for obj in roots:
        obj.parent = root
    root.scale = (factor,) * 3
    root.location = (-(lo.x + hi.x) * factor / 2, -(lo.y + hi.y) * factor / 2, -lo.z * factor)
    bpy.context.view_layer.update()
    # Imported skin matrices can invalidate cached mesh bounds during parenting.
    # Check the evaluated result rather than trusting the source object's cache.
    actual_lo, actual_hi = bounds(meshes)
    root.location += Vector((-(actual_lo.x + actual_hi.x) / 2,
                             -(actual_lo.y + actual_hi.y) / 2, -actual_lo.z))
    bpy.context.view_layer.update()
    actual_lo, actual_hi = bounds(meshes)
    if abs(actual_lo.z) > .002 or abs(actual_hi.z - actual_lo.z - 2) > .005:
        raise ValueError("Metric normalization failed")
    original_triangles = triangle_count(meshes)
    faceplate = add_faceplate(arm, meshes, names)
    sockets = add_sockets(arm, meshes, names)
    ratio = min(1, args.triangles / original_triangles)
    for obj in meshes:
        select_only([obj])
        # Collapse evaluated BASE geometry only; applying the armature would bake the skin.
        if len(obj.data.polygons) > 1000 and ratio < 1:
            modifier = obj.modifiers.new("REZ_Working_LOD", "DECIMATE")
            modifier.ratio = ratio
            modifier.use_collapse_triangulate = True
            while obj.modifiers.find(modifier.name) > 0:
                bpy.ops.object.modifier_move_up(modifier=modifier.name)
            bpy.ops.object.modifier_apply(modifier=modifier.name)
        bpy.ops.object.vertex_group_limit_total(limit=4)
        bpy.ops.object.vertex_group_normalize_all(lock_active=False)
    image_info = []
    for image in bpy.data.images:
        if image.type != "IMAGE" or not image.size[0] or not image.size[1]:
            continue
        old = list(image.size)
        largest = max(old)
        if largest > args.texture_size:
            scale = args.texture_size / largest
            image.scale(max(1, round(old[0] * scale)), max(1, round(old[1] * scale)))
            image.pack()
        image_info.append({"name": image.name, "source_size": old, "working_size": list(image.size)})
    # Verify the output's influences before authoring clips or exporting it.
    no_weights, bad_weights = 0, 0
    bone_names = set(b.name for b in arm.data.bones)
    for obj in meshes:
        group_names = {g.index: g.name for g in obj.vertex_groups}
        for vertex in obj.data.vertices:
            weights = [g.weight for g in vertex.groups if group_names.get(g.group) in bone_names and g.weight > 0]
            no_weights += not weights
            bad_weights += bool(weights) and (len(weights) > 4 or abs(sum(weights) - 1) > .002)
    if no_weights or bad_weights:
        raise ValueError(f"Invalid skin: {no_weights} unweighted, {bad_weights} non-normalized vertices")
    actions = make_actions(arm, names)
    # Entering edit mode and authoring the actions resolves the imported bind
    # caches. Recheck the final rest geometry, including the feet and sockets.
    bpy.context.scene.frame_set(1)
    reset_pose(arm)
    actual_lo, actual_hi = bounds(meshes)
    root.location += Vector((-(actual_lo.x + actual_hi.x) / 2,
                             -(actual_lo.y + actual_hi.y) / 2, -actual_lo.z))
    bpy.context.view_layer.update()
    actual_lo, actual_hi = bounds(meshes)
    if abs(actual_lo.z) > .002 or abs(actual_hi.z - actual_lo.z - 2) > .005:
        raise ValueError("Final rig dimensions changed during preparation")
    faceplate["hinge_world_m"] = list(arm.matrix_world @ arm.pose.bones["REZ_Faceplate"].head)
    for socket in sockets:
        marker = bpy.data.objects[socket["name"]]
        socket["rest_world_m"] = list(marker.evaluated_get(bpy.context.evaluated_depsgraph_get()).matrix_world.translation)
    output.mkdir(parents=True)
    # Export selection includes hierarchy parents, excludes Blender's bone widget.
    select_only([root] + list(root.children_recursive), active=arm)
    target = output / "REZ-Mark85-Working.glb"
    bpy.ops.export_scene.gltf(filepath=str(target), export_format="GLB", use_selection=True,
                              export_animations=True, export_animation_mode="ACTIONS", export_skins=True,
                              export_all_influences=False, export_materials="EXPORT", export_extras=True,
                              export_rest_position_armature=False, export_current_frame=True,
                              export_cameras=False, export_lights=False)
    # The exporter samples every action and can leave the source in its data
    # rest pose. Restore the imported default pose before saving/rendering.
    reset_pose(arm)
    checked_lo, checked_hi = bounds(meshes)
    if (checked_lo - actual_lo).length > .005 or (checked_hi - actual_hi).length > .005:
        raise ValueError("Exporter altered the working asset's default pose")
    after = inspect(target)
    if after["joints"] < 67 or after["animations"] < 4:
        raise ValueError("Export lost the rig or authored clips")
    report = {"source": report, "working": after, "triangles_before": original_triangles,
              "triangles_after": triangle_count(meshes), "height_m": 2, "source_to_metre_scale": factor,
              "textures": image_info, "faceplate": faceplate, "animations": [a.name for a in actions],
              "effect_sockets": sockets, "rest_bounds_m": [list(actual_lo), list(actual_hi)],
              "skin_check": {"unweighted_vertices": no_weights, "invalid_weight_vertices": bad_weights},
              "game_ready": False, "pending": ["Actual GTA target skeleton and bind transforms",
              "Native model/material/LOD import and addon registration", "Helmet interior and under-mask face",
              "Collision-aware flight/game adapter, effects, hits, HUD and in-game validation"]}
    (output / "asset-report.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    (output / "ATTRIBUTION.txt").write_text(
        "Iron-Man Mark 85 | Rigged — 9A Films / Nihar Arora\n"
        "https://sketchfab.com/3d-models/iron-man-mark-85-rigged-dde1085c464d4f8da259fe6669ae4dd2\n"
        "Original model: LLIypuk; original listing credits modeling by Harlow fx.\n"
        "https://sketchfab.com/3d-models/iron-man-mark-85-8da781aa74024366844b36444c650d69\n"
        "CC BY 4.0: https://creativecommons.org/licenses/by/4.0/\n"
        "REZ modifications: working geometry/texture reduction, metric wrapper, independent faceplate bone, "
        "hover/cruise/repulsor/faceplate development clips. Original source remains unchanged.\n"
        "This is a Blender/glTF development checkpoint, NOT an installable GTA mod.\n", encoding="utf-8")
    bpy.ops.wm.save_as_mainfile(filepath=str(output / "REZ-Mark85-Working.blend"))
    if args.preview:
        render_preview(arm, names, meshes, output)
    if digest(source) != report["source"]["sha256"]:
        raise ValueError("Original asset changed while preparing the working copy")
    print("REZ_MK85_ASSET_OK", json.dumps({"triangles": report["triangles_after"],
          "joints": after["joints"], "animations": after["animations"], "bytes": target.stat().st_size}))


if __name__ == "__main__":
    main()
