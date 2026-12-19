"""Fresh Blender import check for a development GLB. Run with --python-exit-code 1."""
import argparse
import json
import math
from pathlib import Path
import struct
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from game_rig import load_rig


def require(ok, message):
    if not ok:
        raise ValueError(message)


def local_transform(node):
    if "matrix" in node:
        require(not any(k in node for k in ("translation", "rotation", "scale")), "Mixed matrix and TRS")
        values = node["matrix"]
        require(len(values) == 16, "Bad glTF matrix")
        return Matrix([values[i:i+4] for i in range(0, 16, 4)]).transposed()
    x, y, z, w = node.get("rotation", (0, 0, 0, 1))
    q = Quaternion((w, x, y, z))
    require(abs(q.magnitude - 1) < .001, "Bad glTF quaternion")
    return Matrix.LocRotScale(Vector(node.get("translation", (0, 0, 0))), q.normalized(),
                               Vector(node.get("scale", (1, 1, 1))))


def glb_world_joints(path):
    # Read the actual exported node axes before Blender can change bone roll.
    with path.open("rb") as stream:
        header = stream.read(20)
        require(len(header) == 20, "Short GLB header")
        magic, version, size, length, kind = struct.unpack("<4sIII4s", header)
        require((magic, version, kind) == (b"glTF", 2, b"JSON") and size == path.stat().st_size
                and 0 < length <= min(size - 20, 16 << 20) and length % 4 == 0, "Bad GLB header")
        doc = json.loads(stream.read(length))
    nodes = doc["nodes"]
    require(0 < len(nodes) <= 16384, "Unexpected GLB node count")
    skin, = doc["skins"]
    joints = set(skin["joints"])
    require(len(joints) == len(skin["joints"]), "Duplicate skin joint")
    roots = doc["scenes"][doc.get("scene", 0)]["nodes"]
    stack = [(i, Matrix.Identity(4)) for i in roots]
    seen, result = set(), {}
    while stack:
        i, parent = stack.pop()
        require(type(i) is int and 0 <= i < len(nodes) and i not in seen, "Invalid GLB node graph")
        seen.add(i)
        node = nodes[i]
        world = parent @ local_transform(node)
        require(all(math.isfinite(x) for row in world for x in row), "Nonfinite node transform")
        if i in joints:
            require(node["name"] not in result, "Duplicate GLB joint name")
            result[node["name"]] = world
        stack.extend((child, world) for child in node.get("children", []))
    require(len(result) == len(joints), "Unreachable GLB joints")
    return result


def verify_transforms(raw, bones):
    # Native Z-up to glTF Y-up, applied to both basis and origin.
    axis = Matrix(((1, 0, 0, 0), (0, 0, 1, 0), (0, -1, 0, 0), (0, 0, 0, 1)))
    require(set(raw) == {b["name"] for b in bones}, "Unexpected raw GLB joints")
    matrices, errors = [], {}
    for b in bones:
        parent, name = b["parent"], b["name"]
        local = local_transform(b)
        world = matrices[parent] @ local if parent >= 0 else local
        matrices.append(world)
        diff = raw[name] - axis @ world @ axis.transposed()
        errors[name] = max(abs(x) for row in diff for x in row)
    worst = max(errors, key=errors.get)
    require(errors[worst] < 1e-4, f"{worst}: GLB world transform error {errors[worst]}")
    return matrices, errors[worst]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", type=Path)
    parser.add_argument("--native-reference", type=Path, required=True)
    parser.add_argument("--fit-report", type=Path, required=True)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    report = json.loads(args.fit_report.read_text(encoding="utf8"))
    bones = load_rig(args.native_reference)["bones"]
    matrices, matrix_error = verify_transforms(glb_world_joints(args.target), bones)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(args.target.resolve()))
    bpy.context.view_layer.update()
    objects = bpy.context.scene.objects
    arm, = [o for o in objects if o.type == "ARMATURE"]
    native = {b["name"] for b in bones}
    require(set(arm.pose.bones.keys()) == native, "Foreign or missing joints")
    errors = {}
    for b in bones:
        name, parent = b["name"], b["parent"]
        joint = arm.pose.bones[name]
        require((joint.parent.name if joint.parent else None) ==
                (bones[parent]["name"] if parent >= 0 else None), f"{name}: wrong parent")
        errors[name] = (arm.matrix_world @ joint.head - matrices[b["index"]].translation).length
    require(errors["SKEL_Pelvis"] < 5e-5, "Native pelvis moved")
    require(max(errors.values()) < 1e-4, f"Native joint moved: {max(errors, key=errors.get)} {max(errors.values())}")
    prefix = "REZ_Bound_Socket_"
    markers = {o.name for o in objects if o.name.startswith(prefix)}
    palms = {}
    if markers or "effect_origins" in report:
        expected = {"Palm_L": "SKEL_L_Hand", "Palm_R": "SKEL_R_Hand", "Chest": "SKEL_Spine5",
                    "Boot_L": "SKEL_L_Foot", "Boot_R": "SKEL_R_Foot"}
        origins = report["effect_origins"]
        require(len(origins) == 5 and markers == {prefix+k for k in expected}
                == {item["name"] for item in origins}, "Unexpected effect origins")
        native_world = {b["name"]: m for b, m in zip(bones, matrices, strict=True)}
        for item in origins:
            marker = objects[item["name"]]
            bone = expected[marker.name[len(prefix):]]
            require(marker.parent == arm and marker.parent_type == "BONE"
                    and marker.parent_bone == item["native_bone"] == bone, f"{marker.name}: wrong parent")
            point = marker.matrix_world.translation
            local = Vector(marker["native_joint_local_origin"])
            require((point - Vector(item["world_m"])).length < 5e-5
                    and (local - Vector(item["joint_local_m"])).length < 5e-5
                    and (point - native_world[bone] @ local).length < 5e-5,
                    f"{marker.name}: origin mismatch")
            if "Palm_" in marker.name:
                palms[marker.name] = point.copy()
    palm_distances = {k: math.inf for k in palms}
    graph = bpy.context.evaluated_depsgraph_get()
    lo, hi = [math.inf]*3, [-math.inf]*3
    plates, used = set(), set()
    triangles = vertices = plate_triangles = 0
    drift = 0.
    for obj in objects:
        if any(b.custom_shape == obj for b in arm.pose.bones):
            continue  # Blender generates a display-only Icosphere on import.
        if obj.type != "MESH":
            continue
        require(obj.find_armature() == arm, f"{obj.name}: missing skin")
        plate = obj.name.startswith("REZ_Faceplate_")
        if plate:
            plates.add(obj.name)
        evaluated = obj.evaluated_get(graph)
        mesh = evaluated.data
        require(len(mesh.vertices) == len(obj.data.vertices) > 0, f"{obj.name}: vertex mismatch")
        for v in mesh.vertices:
            groups = [(obj.vertex_groups[g.group].name, g.weight) for g in v.groups if g.weight != 0]
            require(1 <= len(groups) <= 4 and all(n in native and 0 < w <= 1 for n, w in groups)
                    and abs(sum(w for _, w in groups)-1) < .0001, f"{obj.name}:{v.index} invalid weights")
            used.update(n for n, _ in groups)
            if plate:
                require(len(groups) == 1 and groups[0][0] == "SKEL_Head", "Nonrigid plate")
            p = evaluated.matrix_world @ v.co
            require(all(math.isfinite(x) for x in p), f"{obj.name}: nonfinite position")
            drift = max(drift, (p - obj.matrix_world @ obj.data.vertices[v.index].co).length)
            for i in range(3):
                lo[i], hi[i] = min(lo[i], p[i]), max(hi[i], p[i])
        if palms and any(m and "lights" in m.name.lower() for m in mesh.materials):
            light_ids = {i for poly in mesh.polygons
                         if "lights" in mesh.materials[poly.material_index].name.lower()
                         for i in poly.vertices}
            for i in light_ids:
                point = evaluated.matrix_world @ mesh.vertices[i].co
                for name, palm in palms.items():
                    palm_distances[name] = min(palm_distances[name], (palm-point).length)
        mesh.calc_loop_triangles()
        count = len(mesh.loop_triangles)
        require(count and all(all(0 <= i < len(mesh.vertices) for i in t.vertices)
                              for t in mesh.loop_triangles), f"{obj.name}: invalid triangles")
        triangles += count
        vertices += len(mesh.vertices)
        if plate:
            plate_triangles += count
    require(all(d < .03 for d in palm_distances.values()), f"Palm light distances {palm_distances}")
    require(drift < 5e-5, f"Rest skin drift {drift}")
    require(plates == set(report["faceplate_meshes"]) and len(plates) == 2 and plate_triangles == 1051,
            f"Unexpected faceplate split {plates}, {plate_triangles}")
    require(triangles == report["triangles"], f"Triangle mismatch {triangles}")
    for actual, expected in zip((lo, hi), report["fitted_bounds_m"], strict=True):
        require((Vector(actual)-Vector(expected)).length < 5e-5, f"Bounds mismatch {actual}, {expected}")
    hinge = objects["REZ_Faceplate_Hinge"]
    require(hinge.parent == arm and hinge.parent_bone == "SKEL_Head", "Wrong hinge parent")
    require((hinge.matrix_world.translation - Vector(report["faceplate_hinge_m"])).length < 5e-5,
            f"Hinge moved {hinge.matrix_world.translation}")
    if markers:
        hinge_local = Vector(hinge["native_head_local_origin"])
        require((hinge.matrix_world.translation - native_world["SKEL_Head"] @ hinge_local).length < 5e-5,
                "Hinge native head-local origin mismatch")
    # Test a real pose change independently of the declared skin weights.
    head = arm.pose.bones["SKEL_Head"]
    initial = arm.matrix_world @ head.matrix
    hinge_before = hinge.matrix_world.translation.copy()
    head.matrix_basis = Matrix.Rotation(.35, 4, "Z") @ head.matrix_basis
    bpy.context.view_layer.update()
    delta = arm.matrix_world @ head.matrix @ initial.inverted()
    require((hinge.matrix_world.translation - delta @ hinge_before).length < 5e-5,
            "Hinge does not track posed head")
    posed_error = 0.
    for name in plates:
        obj = objects[name]
        evaluated = obj.evaluated_get(bpy.context.evaluated_depsgraph_get())
        for v in evaluated.data.vertices:
            expected = delta @ (obj.matrix_world @ obj.data.vertices[v.index].co)
            posed_error = max(posed_error, (evaluated.matrix_world @ v.co - expected).length)
    require(posed_error < 5e-5, f"Plate moved relative to posed head {posed_error}")
    print("REZ_FIT_IMPORT_OK", json.dumps(dict(game_ready=False, joints=len(native),
          effect_origins=len(markers), palm_light_distances_m=palm_distances,
          max_world_matrix_error=matrix_error, weighted=len(used), vertices=vertices, triangles=triangles, plate_triangles=plate_triangles,
          max_joint_error_m=max(errors.values()), drift_m=drift, posed_plate_error_m=posed_error)))


if __name__ == "__main__":
    main()
