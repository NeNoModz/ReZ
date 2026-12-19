"""Check real exported Mark 85 binary skin/animation data, not just JSON labels."""
import argparse
import json
import math
from pathlib import Path
import struct

from inspect_suit import inspect, read_document


class Accessors:
    def __init__(self, path, document):
        self.path, self.document, self.binary = Path(path), document, None
        with self.path.open("rb") as stream:
            stream.seek(12)
            while stream.tell() < self.path.stat().st_size:
                size, kind = struct.unpack("<I4s", stream.read(8))
                if kind == b"BIN\x00":
                    self.binary = (stream.tell(), size)
                    break
                stream.seek(size, 1)
        if self.binary is None:
            raise ValueError("Prepared asset must be a GLB with embedded data")

    def read(self, index):
        accessor = self.document["accessors"][index]
        if "sparse" in accessor:
            raise ValueError("Expand sparse accessors before the preparation check")
        count = accessor["count"]
        components = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[accessor["type"]]
        code = {5121: "B", 5123: "H", 5125: "I", 5126: "f"}[accessor["componentType"]]
        fmt = struct.Struct("<" + code * components)
        if not 0 < count <= 5_000_000:
            raise ValueError("Invalid prepared accessor count")
        view = self.document["bufferViews"][accessor["bufferView"]]
        if view.get("buffer", 0) != 0:
            raise ValueError("Prepared data must be embedded")
        stride = view.get("byteStride", fmt.size)
        offset = accessor.get("byteOffset", 0)
        length = (count - 1) * stride + fmt.size
        start = view.get("byteOffset", 0) + offset
        if stride < fmt.size or offset + length > view["byteLength"] or start + length > self.binary[1]:
            raise ValueError("Prepared accessor exceeds its binary view")
        with self.path.open("rb") as stream:
            stream.seek(self.binary[0] + start)
            data = stream.read(length)
        if len(data) != length:
            raise ValueError("Truncated prepared accessor")
        values = [fmt.unpack_from(data, i * stride) for i in range(count)]
        if any(not all(math.isfinite(v) for v in row) for row in values):
            raise ValueError("Non-finite prepared accessor")
        return values


def check(path):
    intake = inspect(path)
    document, _, _, _ = read_document(Path(path))
    binary = Accessors(path, document)
    nodes = document.get("nodes", [])
    skins = document.get("skins", [])
    if len(skins) != 1 or intake["joints"] != 67:
        raise ValueError("Expected 66 original joints plus the independent faceplate")
    skin = skins[0]
    joints = skin["joints"]
    if len(binary.read(skin["inverseBindMatrices"])) != len(joints):
        raise ValueError("Inverse bind count does not match the rig")
    checked_vertices = 0
    for node in nodes:
        if "mesh" not in node:
            continue
        if node.get("skin") != 0:
            raise ValueError("Prepared armour mesh lost its skin binding")
        for primitive in document["meshes"][node["mesh"]]["primitives"]:
            attrs = primitive["attributes"]
            positions = binary.read(attrs["POSITION"])
            weights, indices = binary.read(attrs["WEIGHTS_0"]), binary.read(attrs["JOINTS_0"])
            if len(weights) != len(positions) or len(indices) != len(positions):
                raise ValueError("Skin/position vertex count mismatch")
            for w, j in zip(weights, indices):
                if min(w) < 0 or abs(sum(w) - 1) > .002 or not any(v > 0 for v in w):
                    raise ValueError("Invalid skin weights")
                if any(type(v) is not int or not 0 <= v < len(joints) for v in j):
                    raise ValueError("Skin joint index outside the rig")
            if any(i[0] >= len(positions) for i in binary.read(primitive["indices"])):
                raise ValueError("Triangle index outside the mesh")
            checked_vertices += len(positions)
    required = {"REZ_Hover", "REZ_Cruise", "REZ_Repulsor_Aim", "REZ_Faceplate_Open"}
    animations = {}
    for animation in document.get("animations", []):
        moving = set()
        duration = 0
        for channel in animation["channels"]:
            sampler = animation["samplers"][channel["sampler"]]
            times, values = binary.read(sampler["input"]), binary.read(sampler["output"])
            if len(times) < 2 or any(b[0] <= a[0] for a, b in zip(times, times[1:])):
                raise ValueError("Invalid animation times")
            if sampler.get("interpolation", "LINEAR") not in ("LINEAR", "STEP") or len(values) != len(times):
                raise ValueError("Expected baked animation keys")
            duration = max(duration, times[-1][0] - times[0][0])
            if any(any(abs(a - b) > 1e-5 for a, b in zip(values[0], value)) for value in values[1:]):
                moving.add(nodes[channel["target"]["node"]].get("name", ""))
        if duration <= 0 or not moving:
            raise ValueError("Clip contains no actual movement: " + animation.get("name", ""))
        animations[animation["name"]] = {"duration_seconds": duration, "moving_bones": sorted(moving)}
    if set(animations) != required or "REZ_Faceplate" not in animations["REZ_Faceplate_Open"]["moving_bones"]:
        raise ValueError("Required clips or the moving faceplate are missing")
    sockets = {n.get("name") for n in nodes if n.get("name", "").startswith("REZ_Socket_")}
    if sockets != {"REZ_Socket_" + n for n in ("Palm_L", "Palm_R", "Chest", "Boot_L", "Boot_R")}:
        raise ValueError("Effect origin nodes missing")
    return {"file": Path(path).name, "sha256": intake["sha256"], "vertices_checked": checked_vertices,
            "joints": len(joints), "triangles": intake["triangles"], "animations": animations,
            "effect_origins": sorted(sockets), "binary_asset_checked": True, "game_ready": False}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", type=Path)
    args = parser.parse_args()
    print(json.dumps(check(args.model), indent=2))
