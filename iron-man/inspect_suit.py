"""Read-only suit asset intake. Reports missing rig/material/faceplate work.

This inspects a legitimately downloaded GLB/glTF. It neither downloads viewer
geometry nor treats a textured preview as an installable GTA model.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import struct

MAX_BYTES = 512 << 20
MAX_JSON = 16 << 20


def read_document(path):
    """Read bounded JSON, seek over textures/geometry, and hash in small chunks."""
    size = path.stat().st_size
    if size > MAX_BYTES:
        raise ValueError("Model exceeds the 512 MiB intake limit")
    with path.open("rb") as stream:
        header = stream.read(12)
        binary_size = None
        if header[:4] == b"glTF":
            if len(header) != 12:
                raise ValueError("Truncated GLB header")
            _, version, expected = struct.unpack("<4sII", header)
            if version != 2 or expected != size:
                raise ValueError("Expected a complete GLB 2 file")
            document, binary_size, at, have_binary = None, 0, 12, False
            while at < size:
                chunk = stream.read(8)
                if len(chunk) != 8:
                    raise ValueError("Truncated GLB chunk header")
                length, kind = struct.unpack("<I4s", chunk)
                if length % 4 or at + 8 + length > size:
                    raise ValueError("Invalid GLB chunk length")
                if kind == b"JSON":
                    if document is not None or at != 12 or length > MAX_JSON:
                        raise ValueError("GLB must start with one bounded JSON chunk")
                    document = json.loads(stream.read(length).decode("utf-8"))
                else:
                    if kind == b"BIN\x00":
                        if have_binary:
                            raise ValueError("Duplicate GLB binary chunk")
                        have_binary, binary_size = True, length
                    stream.seek(length, 1)
                at += 8 + length
            if document is None:
                raise ValueError("Missing GLB JSON")
        else:
            if size > MAX_JSON:
                raise ValueError("glTF JSON exceeds the 16 MiB intake limit")
            stream.seek(0)
            document = json.load(stream)
        stream.seek(0)
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    return document, binary_size, size, digest


def inspect(path):
    path = Path(path)
    document, binary_size, size, digest = read_document(path)
    if document.get("asset", {}).get("version") != "2.0":
        raise ValueError("Expected glTF 2.0")
    nodes = document.get("nodes", [])
    accessors = document.get("accessors", [])
    # Reject cycles before any rig/scene traversal. Bounds are checked even for
    # unused nodes: those still need to be repaired before Blender conversion.
    visiting, visited = set(), set()

    def visit(index):
        if type(index) is not int or not 0 <= index < len(nodes):
            raise ValueError("Node index outside the document")
        if index in visiting:
            raise ValueError("Cyclic node graph")
        if index in visited:
            return
        visiting.add(index)
        for child in nodes[index].get("children", []):
            visit(child)
        visiting.remove(index)
        visited.add(index)

    if len(nodes) > 4096:
        raise ValueError("Too many nodes")
    try:
        for index in range(len(nodes)):
            visit(index)
    except RecursionError as error:
        raise ValueError("Node graph is too deep") from error
    for node in nodes:
        for key in ("matrix", "translation", "rotation", "scale"):
            if any(type(x) not in (int, float) or not math.isfinite(x) for x in node.get(key, [])):
                raise ValueError("Non-finite node transform")
    external = []
    for item in document.get("images", []) + document.get("buffers", []):
        uri = item.get("uri")
        if not uri or uri.startswith("data:"):
            continue
        if ":" in uri or "\\" in uri or "?" in uri or "#" in uri or "%" in uri:
            raise ValueError("Only local relative asset URIs are accepted")
        local = (path.parent / uri).resolve()
        if not local.is_relative_to(path.parent.resolve()):
            raise ValueError("Asset URI leaves the model folder")
        if not local.is_file():
            raise ValueError("Missing external asset: " + uri)
        external.append(uri)
    if binary_size is not None:
        for buffer in document.get("buffers", []):
            if not buffer.get("uri") and buffer.get("byteLength", 0) > binary_size:
                raise ValueError("GLB buffer exceeds the binary chunk")

    def count(index):
        if type(index) is not int or not 0 <= index < len(accessors):
            raise ValueError("Accessor index outside the document")
        value = accessors[index].get("count", 0)
        if type(value) is not int or not 0 <= value <= 5_000_000:
            raise ValueError("Invalid accessor count")
        return value

    triangles, skinned, mesh_count = 0, 0, 0
    for mesh in document.get("meshes", []):
        mesh_count += 1
        for primitive in mesh.get("primitives", []):
            attrs = primitive.get("attributes", {})
            if primitive.get("mode", 4) != 4:
                raise ValueError("Triangulate the suit before intake")
            n = count(primitive.get("indices", attrs.get("POSITION")))
            if n % 3:
                raise ValueError("Triangle primitive has incomplete indices")
            triangles += n // 3
            if "JOINTS_0" in attrs and "WEIGHTS_0" in attrs:
                skinned += 1
    joints = set()
    for skin in document.get("skins", []):
        for index in skin.get("joints", []):
            if type(index) is not int or not 0 <= index < len(nodes):
                raise ValueError("Skin joint outside the node list")
            joints.add(index)
    names = [str(node.get("name", "")) for node in nodes]
    faceplates = [name for name in names if any(word in name.lower() for word in ("faceplate", "visor", "facemask"))]
    materials = document.get("materials", [])
    blockers = []
    if not mesh_count or not triangles:
        blockers.append("No triangle mesh")
    if not joints or not skinned:
        blockers.append("No weighted character rig; segmented bone-attached armour or rigging is required")
    if not faceplates:
        blockers.append("No separately named moving faceplate; inspect and separate/rig the mask")
    if not materials:
        blockers.append("No materials")
    extras = document.get("asset", {}).get("extras", {})
    return {
        "file": path.name, "sha256": digest, "bytes": size,
        "asset_title": extras.get("title", path.stem),
        "provenance": {k: extras[k] for k in ("author", "license", "source") if k in extras},
        "mesh_count": mesh_count,
        "triangles": triangles, "joints": len(joints), "weighted_primitives": skinned,
        "joint_names": [names[index] for index in sorted(joints)],
        "animations": len(document.get("animations", [])), "faceplate_candidates": faceplates,
        "materials": [m.get("name", "unnamed") for m in materials],
        "external_assets": external, "preparation_needed": blockers,
        "game_ready": False,
        "note": "Intake only. Game skeleton matching, per-part pivots, materials, LODs, collision, addon archetypes and in-game validation remain required.",
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(inspect(args.model), indent=2, ensure_ascii=False))
    except (ValueError, OSError, KeyError, TypeError) as error:
        parser.exit(2, "Asset not accepted: " + str(error) + "\n")
