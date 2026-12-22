"""Blender round-trip check of the actual exported working GLB.

blender -b --factory-startup --python check_blender_asset.py -- model.glb
This checks asset-space alignment; it does not validate the GTA game adapter.
"""
import json
from pathlib import Path
import shutil
import struct
import sys
import tempfile

import bpy
from mathutils import Vector


def import_default_nodes(path):
    # Blender auto-plays animation zero on import. A throwaway copy with only
    # the animation *metadata* omitted lets us inspect the actual default node
    # transforms, without changing the mesh, skin, material or binary payload.
    with tempfile.TemporaryDirectory(prefix="rez-neutral-check-") as temp:
        neutral = Path(temp) / "neutral.glb"
        with Path(path).open("rb") as source, neutral.open("wb") as target:
            magic, version, size = struct.unpack("<4sII", source.read(12))
            length, kind = struct.unpack("<I4s", source.read(8))
            if magic != b"glTF" or version != 2 or kind != b"JSON" or length > 16 << 20:
                raise ValueError("Expected a bounded prepared GLB 2")
            document = json.loads(source.read(length))
            document.pop("animations", None)
            body = json.dumps(document, separators=(",", ":")).encode()
            body += b" " * (-len(body) % 4)
            target.write(struct.pack("<4sIII4s", magic, version, size + len(body) - length, len(body), b"JSON"))
            target.write(body)
            shutil.copyfileobj(source, target)
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=str(neutral))
        bpy.context.view_layer.update()


def check(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(path))
    bpy.context.view_layer.update()
    clips = len(bpy.data.actions)
    if clips != 4:
        raise ValueError("Round-trip lost an authored clip")
    import_default_nodes(path)
    arms = [o for o in bpy.context.scene.objects if o.type == "ARMATURE"]
    if len(arms) != 1 or len(arms[0].data.bones) != 67:
        raise ValueError("Round-trip lost the expected armature")
    arm = arms[0]
    graph = bpy.context.evaluated_depsgraph_get()
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH" and o.find_armature() == arm]
    points = []
    for obj in meshes:
        evaluated = obj.evaluated_get(graph)
        points.extend(evaluated.matrix_world @ v.co for v in evaluated.data.vertices)
    lo = Vector(tuple(min(p[i] for p in points) for i in range(3)))
    hi = Vector(tuple(max(p[i] for p in points) for i in range(3)))
    if abs(lo.z) > .01 or abs(hi.z - lo.z - 2) > .01:
        raise ValueError("Imported GLB no longer stands at the expected metric origin: " + str([list(lo),list(hi)]))
    mask = arm.matrix_world @ arm.pose.bones["REZ_Faceplate"].head
    if not 1.8 <= mask.z <= 2.1:
        raise ValueError("Round-trip moved the mask hinge away from the forehead")
    sockets = [o for o in bpy.context.scene.objects if o.name.startswith("REZ_Socket_")]
    if len(sockets) != 5:
        raise ValueError("Round-trip lost effect origins")
    errors = {}
    for label, name in (("Palm_L", "LeftHand"), ("Palm_R", "RightHand")):
        bone_name = next(b.name for b in arm.data.bones if b.name.split(":")[-1].split("_")[0] == name)
        samples = []
        for obj in meshes:
            if not any(s.material and s.material.name.startswith("Lights") for s in obj.material_slots):
                continue
            group = obj.vertex_groups.get(bone_name)
            evaluated = obj.evaluated_get(graph)
            if group:
                samples += [evaluated.matrix_world @ evaluated.data.vertices[v.index].co for v in obj.data.vertices
                            if any(g.group == group.index and g.weight > .75 for g in v.groups)]
        if not samples:
            raise ValueError("Round-trip lost palm light geometry")
        marker = bpy.data.objects["REZ_Socket_" + label].evaluated_get(graph).matrix_world.translation
        distance = min((p - marker).length for p in samples)
        if distance > .03:
            raise ValueError("Palm effect origin detached from its light geometry")
        errors[label] = distance
    result = {"asset": Path(path).name, "roundtrip_checked": True, "game_ready": False,
              "bounds_m": [list(lo), list(hi)], "faceplate_hinge_m": list(mask),
              "palm_origin_distance_m": errors, "joints": 67, "clips": clips}
    print("REZ_MK85_ROUNDTRIP_OK " + json.dumps(result), flush=True)
    return result


if __name__ == "__main__":
    check(Path(sys.argv[sys.argv.index("--") + 1]).resolve())
