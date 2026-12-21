"""Fit the prepared Mark 85 to a validated decoded game skeleton in Blender.

This produces private DEVELOPMENT glTF/Blender data, not a native game model.
The original suit and reference are read-only. The native pelvis origin stays
unchanged. Animation clips from the different source skeleton are not copied.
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
from game_rig import load_rig
from prepare_mk85 import canon, select_only, bounds, triangle_count


def digest(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def native_matrices(rig):
    """Use native joint axes, never Blender's oriented bone-display matrices."""
    by_index, by_name = [], {}
    for bone in rig["bones"]:
        x, y, z, w = bone["rotation"]
        local = Matrix.LocRotScale(Vector(bone["translation"]),
                                  Quaternion((w, x, y, z)).normalized(), Vector(bone["scale"]))
        world = by_index[bone["parent"]] @ local if bone["parent"] >= 0 else local
        by_index.append(world)
        by_name[bone["name"]] = world
    return by_name


def mapping():
    result = {"Hips": "SKEL_Pelvis", "Spine": "SKEL_Spine2",
              "Spine1": "SKEL_Spine4", "Spine2": "SKEL_Spine5",
              "Neck": "SKEL_Neck1", "Head": "SKEL_Head"}
    for side, letter in (("Left", "L"), ("Right", "R")):
        for source, target in (("Shoulder", "Clavicle"), ("Arm", "UpperArm"),
                               ("ForeArm", "Forearm"), ("Hand", "Hand"),
                               ("UpLeg", "Thigh"), ("Leg", "Calf"),
                               ("Foot", "Foot"), ("ToeBase", "Toe0")):
            result[side + source] = f"SKEL_{letter}_{target}"
        for finger, digit in (("Thumb", 0), ("Index", 1), ("Middle", 2),
                              ("Ring", 3), ("Pinky", 4)):
            for joint in range(1, 4):
                # Non-thumb x0 bones are metacarpals, not the knuckles that
                # start the source finger chains. Thumb 00 is its base joint.
                index = joint - 1 if finger == "Thumb" else joint
                result[f"{side}Hand{finger}{joint}"] = f"SKEL_{letter}_Finger{digit}{index}"
    return result


def frame(direction, secondary):
    """Right-handed anatomical frame, independent of imported bone roll/tails."""
    if direction.length < 1e-5:
        raise ValueError("Degenerate anatomical segment")
    y = direction.normalized()
    x = secondary - y * secondary.dot(y)
    if x.length < 1e-5:
        raise ValueError("Ambiguous anatomical frame")
    x.normalize()
    z = x.cross(y).normalized()
    return Matrix((x, y, z)).transposed()


def transforms(source, target, links):
    """Blend joint-local, axially scaled transports in the source default pose.

    This is an anatomical initial fit, not a claim of production armour skinning.
    Radial scale stays one so a shorter leg does not shrink panel thickness.
    """
    result, specs = {}, {}
    # An armour shell is not the internal spine. Independent transports at
    # every curved native spine joint fold the chest across weight gradients
    # and bury the reactor. Keep a coherent torso fit, but retain native joint
    # weights for subsequent animation. Intermediate pivots need art review.
    torso_source = source["Head"] - source["Hips"]
    torso_target = target["SKEL_Head"] - target["SKEL_Pelvis"]
    torso_scale = torso_target.length / torso_source.length
    torso_linear = (frame(torso_target, Vector((1, 0, 0)))
                    @ Matrix.Diagonal((1, torso_scale, 1))
                    @ frame(torso_source, Vector((1, 0, 0))).transposed())
    torso = (Matrix.Translation(target["SKEL_Pelvis"])
             @ torso_linear.to_4x4() @ Matrix.Translation(-source["Hips"]))
    next_joint = {"Hips": "Spine", "Spine": "Spine1", "Spine1": "Spine2",
                  "Spine2": "Neck", "Neck": "Head"}
    for side in ("Left", "Right"):
        next_joint.update({side + a: side + b for a, b in (
            ("Shoulder", "Arm"), ("Arm", "ForeArm"), ("ForeArm", "Hand"),
            ("Hand", "HandMiddle1"), ("UpLeg", "Leg"), ("Leg", "Foot"),
            ("Foot", "ToeBase"))})
    for name, native in links.items():
        src, dst = source[name], target[native]
        if name in ("Hips", "Spine", "Spine1", "Spine2", "Neck", "Head"):
            result[name] = torso
            specs[name] = {"target": native, "axial_scale": torso_scale,
                           "fit_mode": "coherent_torso_shell",
                           "source_head_m": list(src), "native_joint_m": list(dst),
                           "fitted_anchor_m": list(torso @ src),
                           "animation_pivot_offset_m": (torso @ src - dst).length,
                           "matrix": [list(row) for row in torso]}
            continue
        if name.endswith("Shoulder"):
            # Keep the collar end on the same shell as the chest; map the outer
            # end to the native upper arm. Its animation pivot remains native.
            dst = torso @ src
        secondary_s = secondary_t = Vector((1, 0, 0))
        side = "Left" if name.startswith("Left") else "Right"
        letter = "L" if side == "Left" else "R"
        if name.endswith("ToeBase"):
            ds = source[side + "Toe_End"] - src
            # No artificial toe end bone: use the two real distal toe roots.
            dt = (target[f"SKEL_{letter}_Toe10"] + target[f"SKEL_{letter}_Toe20"]) * .5 - dst
            scale = 1.0
        elif "Hand" in name and name[-1:].isdigit():
            joint = int(name[-1])
            if joint < 3:
                following = name[:-1] + str(joint + 1)
                ds, dt = source[following] - src, target[links[following]] - dst
                scale = dt.length / ds.length
            else:
                preceding = name[:-1] + "2"
                ds, dt = src - source[preceding], dst - target[links[preceding]]
                scale = 1.0  # target supplies no matching fingertip end joint
        else:
            following = next_joint[name]
            ds, dt = source[following] - src, target[links[following]] - dst
            scale = dt.length / ds.length
        if any(name == side + part for part in ("Arm", "ForeArm")):
            secondary_s = ((source[side + "ForeArm"] - source[side + "Arm"]).cross(
                source[side + "Hand"] - source[side + "ForeArm"]))
            secondary_t = ((target[f"SKEL_{letter}_Forearm"] - target[f"SKEL_{letter}_UpperArm"]).cross(
                target[f"SKEL_{letter}_Hand"] - target[f"SKEL_{letter}_Forearm"]))
        elif "Hand" in name:
            width_s = source[side + "HandIndex1"] - source[side + "HandPinky1"]
            width_t = target[f"SKEL_{letter}_Finger11"] - target[f"SKEL_{letter}_Finger41"]
            if name == side + "Hand":
                secondary_s, secondary_t = width_s, width_t
            else:
                secondary_s = (source[side + "HandMiddle1"] - source[side + "Hand"]).cross(width_s)
                secondary_t = (target[f"SKEL_{letter}_Finger21"] - target[f"SKEL_{letter}_Hand"]).cross(width_t)
        elif name.endswith("Shoulder"):
            secondary_s = secondary_t = Vector((0, 0, 1))
        if not .35 < scale < 2.5 or not math.isfinite(scale):
            raise ValueError(f"Implausible segment scale {name}: {scale}")
        src_frame, dst_frame = frame(ds, secondary_s), frame(dt, secondary_t)
        linear = dst_frame @ Matrix.Diagonal((1, scale, 1)) @ src_frame.transposed()
        transform = Matrix.Translation(dst) @ linear.to_4x4() @ Matrix.Translation(-src)
        if (transform @ src - dst).length > 1e-5:
            raise ValueError("Joint transport failed")
        result[name] = transform
        specs[name] = {"target": native, "axial_scale": scale,
                       "fit_mode": "collar_to_arm" if name.endswith("Shoulder") else "joint_segment",
                       "source_head_m": list(src), "native_joint_m": list(target[native]),
                       "fitted_anchor_m": list(dst),
                       "animation_pivot_offset_m": (dst - target[native]).length,
                       "matrix": [list(row) for row in transform]}
    return result, specs


def bake_mesh(obj, target_arm, fits, links):
    evaluated = obj.evaluated_get(bpy.context.evaluated_depsgraph_get())
    mesh = bpy.data.meshes.new_from_object(evaluated, preserve_all_data_layers=True,
                                         depsgraph=bpy.context.evaluated_depsgraph_get())
    group_names = {group.index: canon(group.name) for group in obj.vertex_groups}
    influences = []
    for vertex in mesh.vertices:
        weights = [(group_names[g.group], g.weight) for g in vertex.groups if g.weight > 1e-7]
        if not weights or len(weights) > 4 or abs(sum(w for _, w in weights) - 1) > .002:
            raise ValueError(f"Invalid source skin in {obj.name}:{vertex.index}")
        if any(n not in fits and n != "REZ_Faceplate" for n, _ in weights):
            raise ValueError("Unmapped weighted source bone")
        total = sum(w for _, w in weights)
        influences.append([(name, weight / total) for name, weight in weights])
    old_normals = [normal.vector.copy() for normal in mesh.corner_normals]
    world_normals = evaluated.matrix_world.to_3x3().inverted().transposed()
    normal_maps = []
    for vertex, weights in zip(mesh.vertices, influences):
        p = evaluated.matrix_world @ vertex.co
        vertex.co = sum((fits["Head" if n == "REZ_Faceplate" else n] @ p * w for n, w in weights), Vector())
        linear = Matrix(((0, 0, 0), (0, 0, 0), (0, 0, 0)))
        for name, weight in weights:
            linear += fits["Head" if name == "REZ_Faceplate" else name].to_3x3() * weight
        if abs(linear.determinant()) < 1e-6:
            raise ValueError("Singular blended vertex transport")
        normal_maps.append(linear.inverted().transposed())
    mesh.update()
    normals = []
    for loop, normal in zip(mesh.loops, old_normals):
        base = world_normals @ normal
        normal = normal_maps[loop.vertex_index] @ base
        normals.append(normal.normalized())
    mesh.normals_split_custom_set(normals)
    result = bpy.data.objects.new("REZ_Game_" + obj.name, mesh)
    bpy.context.scene.collection.objects.link(result)
    # The copied deform layer uses old vertex-group indices. Remove all groups
    # before rebuilding by target names, preserving at most four influences.
    for group in obj.vertex_groups:
        result.vertex_groups.new(name=group.name)
    result.vertex_groups.clear()
    groups = {native: result.vertex_groups.new(name=native) for native in set(links.values())}
    face_ids = set()
    for index, weights in enumerate(influences):
        combined = {}
        for n, w in weights:
            native = links["Head" if n == "REZ_Faceplate" else n]
            combined[native] = combined.get(native, 0) + w
            if n == "REZ_Faceplate" and w > .5:
                face_ids.add(index)
        total = sum(combined.values())
        for native, weight in combined.items():
            groups[native].add([index], weight / total, "REPLACE")
    if face_ids:
        # The supplied faceplate has no triangles crossing its rigid split.
        if any(0 < sum(i in face_ids for i in p.vertices) < len(p.vertices) for p in mesh.polygons):
            raise ValueError("Faceplate split would tear a triangle")
        select_only([result])
        for polygon in mesh.polygons:
            polygon.select = False
        for edge in mesh.edges:
            edge.select = False
        for vertex in mesh.vertices:
            vertex.select = vertex.index in face_ids
        bpy.context.tool_settings.mesh_select_mode = (True, False, False)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.separate(type="SELECTED")
        bpy.ops.object.mode_set(mode="OBJECT")
        plate = next(o for o in bpy.context.selected_objects if o != result)
        plate.name = "REZ_Faceplate_" + obj.name
        outputs = [o for o in (result, plate) if len(o.data.polygons)]
        for empty in (result, plate):
            if empty not in outputs:
                bpy.data.objects.remove(empty, do_unlink=True)
    else:
        outputs = [result]
    for output in outputs:
        output.parent = target_arm
        modifier = output.modifiers.new("NativeSkeleton", "ARMATURE")
        modifier.object = target_arm
        output["game_ready"] = False
    return outputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prepared-blend", type=Path, required=True)
    parser.add_argument("--native-reference", type=Path, required=True)
    parser.add_argument("--reference-glb", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    output = args.output.resolve()
    if output.exists():
        raise ValueError("Use a fresh output directory")
    originals = {str(p.resolve()): digest(p) for p in (
        args.prepared_blend, args.native_reference, args.reference_glb)}
    rig = load_rig(args.native_reference, args.reference_glb)
    native_world = native_matrices(rig)
    bpy.ops.wm.open_mainfile(filepath=str(args.prepared_blend.resolve()))
    arms = [o for o in bpy.context.scene.objects if o.type == "ARMATURE"]
    if len(arms) != 1:
        raise ValueError("Expected one prepared suit armature")
    arm = arms[0]
    if arm.animation_data and arm.animation_data.action:
        raise ValueError("Save prepared suit in its neutral default pose first")
    bpy.context.view_layer.update()
    source = {canon(b.name): arm.matrix_world @ b.head for b in arm.pose.bones}
    socket_sources = {}
    for label, semantic in (("Palm_L", "LeftHand"), ("Palm_R", "RightHand"),
                            ("Chest", "Spine2"), ("Boot_L", "LeftFoot"), ("Boot_R", "RightFoot")):
        marker = bpy.data.objects.get("REZ_Socket_" + label)
        if marker is None:
            raise ValueError("Prepared suit has no effect origin " + label)
        socket_sources[label] = (semantic, marker.matrix_world.translation.copy())
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH" and o.find_armature() == arm]
    source_triangles = triangle_count(meshes)
    before = set(bpy.context.scene.objects)
    bpy.ops.import_scene.gltf(filepath=str(args.reference_glb.resolve()))
    added = set(bpy.context.scene.objects) - before
    target_arm = next(o for o in added if o.type == "ARMATURE")
    target_arm.name = "REZ_Native_Skeleton"
    bpy.context.view_layer.update()
    # Mesh coordinates are world-space; keep this rig's native reference origin.
    if any(abs(target_arm.matrix_world[i][j] - Matrix.Identity(4)[i][j]) > 1e-5
           for i in range(4) for j in range(4)):
        raise ValueError("Unexpected reference armature object transform")
    target = {b.name: target_arm.matrix_world @ b.head for b in target_arm.pose.bones}
    if set(target) != {b["name"] for b in rig["bones"]}:
        raise ValueError("Blender reference joint names disagree with native rig")
    # Bake any imported default joint transforms into the Blender bind pose.
    select_only([target_arm])
    bpy.ops.object.mode_set(mode="POSE")
    bpy.ops.pose.armature_apply(selected=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.context.view_layer.update()
    if max((target_arm.matrix_world @ b.head - target[b.name]).length for b in target_arm.pose.bones) > 1e-5:
        raise ValueError("Reference bind application moved a joint")
    for bone in rig["bones"]:
        target_arm.data.bones[bone["name"]]["native_index"] = bone["index"]
        target_arm.data.bones[bone["name"]]["native_tag"] = bone["tag"]
    links = mapping()
    fits, specs = transforms(source, target, links)
    results = []
    for obj in meshes:
        results.extend(bake_mesh(obj, target_arm, fits, links))
    hinge_world = fits["Head"] @ source["REZ_Faceplate"]
    hinge = bpy.data.objects.new("REZ_Faceplate_Hinge", None)
    bpy.context.scene.collection.objects.link(hinge)
    head_matrix = native_world["SKEL_Head"]
    hinge.parent = target_arm
    hinge.parent_type, hinge.parent_bone = "BONE", "SKEL_Head"
    hinge.matrix_world = Matrix.Translation(hinge_world)
    # Store the joint-local origin explicitly; Blender bone parenting includes
    # its display-tail offset and is not the future game's entity attachment API.
    hinge["native_head_local_origin"] = list(head_matrix.inverted() @ hinge_world)
    hinge["game_ready"] = False
    sockets, socket_report = [], []
    for label, (semantic, source_point) in socket_sources.items():
        native = links[semantic]
        point = fits[semantic] @ source_point
        marker = bpy.data.objects.new("REZ_Bound_Socket_" + label, None)
        bpy.context.scene.collection.objects.link(marker)
        marker.parent, marker.parent_type, marker.parent_bone = target_arm, "BONE", native
        marker.matrix_world = Matrix.Translation(point)
        local = native_world[native].inverted() @ point
        marker["native_joint_local_origin"] = list(local)
        marker["game_ready"] = False
        sockets.append(marker)
        socket_report.append({"name": marker.name, "native_bone": native,
                              "world_m": list(point), "joint_local_m": list(local)})
    # Remove all original meshes, source rig, reference placeholder and studio.
    keep = {target_arm, hinge, *sockets, *results}
    for obj in list(bpy.context.scene.objects):
        if obj not in keep:
            bpy.data.objects.remove(obj, do_unlink=True)
    bpy.context.view_layer.update()
    if triangle_count(results) != source_triangles:
        raise ValueError("Binding changed source triangle count")
    lo, hi = bounds(results)
    # Enforce exact rest geometry reproduction under the target armature.
    graph = bpy.context.evaluated_depsgraph_get()
    drift = max((obj.evaluated_get(graph).matrix_world @ v.co - obj.matrix_world @ base.co).length
                for obj in results for v, base in zip(obj.evaluated_get(graph).data.vertices, obj.data.vertices))
    if drift > .00005:
        raise ValueError(f"Rebinding changed fitted geometry in bind pose: {drift}")
    output.mkdir(parents=True)
    select_only([target_arm, hinge, *sockets, *results], target_arm)
    destination = output / "REZ-Mark85-Native-Rig-Study.glb"
    bpy.ops.export_scene.gltf(filepath=str(destination), export_format="GLB", use_selection=True,
                              export_animations=False, export_skins=True, export_all_influences=False,
                              export_materials="EXPORT", export_extras=True,
                              export_rest_position_armature=True,
                              export_cameras=False, export_lights=False)
    bpy.ops.wm.save_as_mainfile(filepath=str(output / "REZ-Mark85-Native-Rig-Study.blend"))
    report = {"game_ready": False, "native_resource_written": False,
              "source_hashes": originals, "reference_bones": rig["bone_count"],
              "native_pelvis_m": list(target["SKEL_Pelvis"]),
              "fitted_bounds_m": [list(lo), list(hi)], "bind_pose_max_drift_m": drift,
              "triangles": source_triangles, "weighted_bone_mapping": specs,
              "faceplate_meshes": [o.name for o in results if o.name.startswith("REZ_Faceplate_")],
              "faceplate_hinge_m": list(hinge_world),
              "effect_origins": socket_report,
              "pending": ["Native geometry/material/LOD conversion and registration",
                          "Game pose/flight/effects adapter and in-game validation",
                          "Art review of armour panel gaps and articulated fingers"]}
    (output / "native-rig-fit-report.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    if any(digest(Path(path)) != expected for path, expected in originals.items()):
        raise ValueError("A read-only source changed")
    print("REZ_NATIVE_RIG_FIT_OK " + json.dumps({"bones": rig["bone_count"],
          "triangles": source_triangles, "drift_m": drift, "game_ready": False}), flush=True)


if __name__ == "__main__":
    main()
