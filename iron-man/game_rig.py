"""Read-only validation of decoded, uncompressed RSC8 skeleton references.

The supported layout is the version 0x62 skeleton in the user's exported
pedestrian fragment references. This is not an archive reader, resource
writer, or proof of game installability. Offsets are relative to the virtual
payload immediately following the 16-byte RSC8 header.
"""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import struct

VIRTUAL_BASE = 0x50000000
MAX_VIRTUAL = 32 << 20
MAX_RESOURCE = 512 << 20
MAX_GLTF_JSON = 16 << 20
MAX_BONES = 32767  # native signed parent and sibling indices
MAX_NAME = 256
SKELETON_SIZE = 0x70
BONE_SIZE = 0x50
MAX_CANDIDATES = 64


def _virtual_offset(pointer, length, size, label, alignment=1):
    offset = pointer - VIRTUAL_BASE
    if offset < 0 or offset % alignment or length <= 0 or offset + length > size:
        raise ValueError(f"{label}: invalid virtual pointer or extent")
    return offset


def _name(data, pointer):
    offset = _virtual_offset(pointer, 1, len(data), "bone name")
    end = data.find(b"\0", offset, min(len(data), offset + MAX_NAME + 1))
    if end <= offset:
        raise ValueError("missing or unterminated bone name")
    try:
        name = data[offset:end].decode("utf-8")
    except UnicodeDecodeError as error:
        raise ValueError("invalid UTF-8 bone name") from error
    if not name.isprintable():
        raise ValueError("non-printable bone name")
    return name


def _shape(data, offset):
    count = struct.unpack_from("<H", data, offset + 0x6C)[0]
    slots, used = struct.unpack_from("<II", data, offset + 0x18)
    return (
        1 <= count <= MAX_BONES and used == 2 * count
        and used <= slots <= len(data) // 8 and slots & (slots - 1) == 0
    )


def _parse_skeleton(data, offset):
    count = struct.unpack_from("<H", data, offset + 0x6C)[0]
    slots, _ = struct.unpack_from("<II", data, offset + 0x18)
    regions = [(offset, offset + SKELETON_SIZE, "skeleton")]

    def array(field, length, label, alignment):
        pointer = struct.unpack_from("<Q", data, offset + field)[0]
        start = _virtual_offset(pointer, length, len(data), label, alignment)
        regions.append((start, start + length, label))
        return start

    bones_at = array(0x28, count * BONE_SIZE, "bone array", 16)
    root_pointer = struct.unpack_from("<Q", data, bones_at + 0x30)[0]
    if _name(data, root_pointer) != "SKEL_ROOT":
        raise ValueError("expected SKEL_ROOT as first bone")

    hash_at = array(0x20, slots * 8, "hash table", 8)
    inverse_at = array(0x30, count * 64, "inverse bind array", 16)
    parent_at = array(0x40, count * 2, "parent array", 2)
    regions.sort()
    if any(a[1] > b[0] for a, b in zip(regions, regions[1:])):
        raise ValueError("overlapping skeleton data arrays")

    bones = []
    names = set()
    expected_entries = Counter()
    for index in range(count):
        at = bones_at + index * BONE_SIZE
        rotation = struct.unpack_from("<4f", data, at)
        translation = struct.unpack_from("<3f", data, at + 0x10)
        name_hash = struct.unpack_from("<I", data, at + 0x1C)[0]
        scale = struct.unpack_from("<3f", data, at + 0x20)
        name_pointer = struct.unpack_from("<Q", data, at + 0x30)[0]
        name = _name(data, name_pointer)
        start = name_pointer - VIRTUAL_BASE
        end = start + len(name.encode("utf-8")) + 1
        if any(a < end and start < b for a, b, _ in regions):
            raise ValueError(f"bone {index}: name overlaps skeleton data")
        flags, sibling, parent, bone_index, tag, own, descendant_end = (
            struct.unpack_from("<IhhHHHH", data, at + 0x40)
        )
        if name in names:
            raise ValueError(f"bone {index}: duplicate name {name}")
        names.add(name)
        if bone_index != index or own != index:
            raise ValueError(f"bone {index}: native index fields disagree")
        if not -1 <= parent < index:
            raise ValueError(f"bone {index}: invalid parent")
        if struct.unpack_from("<h", data, parent_at + index * 2)[0] != parent:
            raise ValueError(f"bone {index}: parent array disagrees")
        if not (sibling == -1 or index < sibling < count):
            raise ValueError(f"bone {index}: invalid next sibling")
        if not index < descendant_end <= count:
            raise ValueError(f"bone {index}: invalid descendant end")
        if not all(math.isfinite(x) for x in rotation + translation + scale):
            raise ValueError(f"bone {index}: non-finite TRS")
        # Native inverse bind records include metadata in their fourth
        # components. Only validate finiteness, not affine form.
        if not all(math.isfinite(x) for x in struct.unpack_from(
                "<16f", data, inverse_at + index * 64)):
            raise ValueError(f"bone {index}: non-finite inverse bind record")

        bones.append({
            "index": index, "name": name, "name_hash": name_hash,
            "tag": tag, "parent": parent, "translation": list(translation),
            "rotation": list(rotation), "scale": list(scale),
            "flags": flags, "next_sibling": sibling,
            "descendant_end": descendant_end,
        })
        expected_entries[(name_hash, index)] += 1
        expected_entries[(tag, index)] += 1

    # Cross-check the hierarchy's contiguous preorder intervals and sibling
    # links. Multiple independent roots (game helper bones) are legitimate.
    ancestors = []
    last_child = {}
    for bone in bones:
        index, parent = bone["index"], bone["parent"]
        while ancestors and ancestors[-1]["descendant_end"] == index:
            ancestors.pop()
        if (ancestors[-1]["index"] if ancestors else -1) != parent:
            raise ValueError(f"bone {index}: inconsistent descendant interval")
        if ancestors and bone["descendant_end"] > ancestors[-1]["descendant_end"]:
            raise ValueError(f"bone {index}: descendant interval exceeds parent")
        if parent in last_child and last_child[parent]["next_sibling"] != index:
            raise ValueError(f"bone {index}: inconsistent sibling link")
        last_child[parent] = bone
        ancestors.append(bone)
    if any(bone["next_sibling"] != -1 for bone in last_child.values()):
        raise ValueError("last sibling must terminate")

    # These are stored keys, not recomputed name hashes or derived tags.
    entries = Counter()
    keys = set()
    for item in range(slots):
        key, index = struct.unpack_from("<II", data, hash_at + item * 8)
        if key == 0xFFFFFFFF:
            if index != 0:
                raise ValueError("invalid empty hash-table slot")
            continue
        if index >= count:
            raise ValueError("hash-table index outside bone array")
        if key in keys:
            raise ValueError("duplicate hash-table key makes bone lookup ambiguous")
        keys.add(key)
        entries[(key, index)] += 1
    if entries != expected_entries:
        raise ValueError("hash table does not match native bone names/tags")
    return {
        "skeleton_offset": offset,
        "bone_array_offset": bones_at,
        "inverse_bind_offset": inverse_at,
        "parent_array_offset": parent_at,
        "hash_table_offset": hash_at,
        "hash_table_slots": slots,
        "bone_count": count,
        "bones": bones,
    }


def _find_skeleton(data):
    result = None
    candidates = 0
    failure = None
    # Skeleton headers contain aligned 64-bit pointers; scan payload offsets
    # rather than assuming an address specific to a reference file.
    for offset in range(0, len(data) - SKELETON_SIZE + 1, 8):
        if not _shape(data, offset):
            continue
        candidates += 1
        if candidates > MAX_CANDIDATES:
            raise ValueError("too many skeleton candidates")
        try:
            candidate = _parse_skeleton(data, offset)
        except ValueError as error:
            failure = error
            continue
        if result is not None:
            raise ValueError("multiple valid skeletons in decoded reference")
        result = candidate
    if result is None:
        raise ValueError(
            "no valid SKEL_ROOT skeleton in decoded reference"
            + (f": {failure}" if failure else "")
        )
    return result


def _glb_joint_names(path):
    path = Path(path)
    size = path.stat().st_size
    if not 20 <= size <= MAX_RESOURCE:
        raise ValueError("invalid GLB size")
    with path.open("rb") as stream:
        header = stream.read(12)
        if len(header) != 12 or struct.unpack("<4sII", header) != (b"glTF", 2, size):
            raise ValueError("expected complete GLB 2 reference")
        document = None
        have_bin = False
        at = 12
        while at < size:
            chunk = stream.read(8)
            if len(chunk) != 8:
                raise ValueError("truncated GLB chunk header")
            length, kind = struct.unpack("<I4s", chunk)
            if length % 4 or at + 8 + length > size:
                raise ValueError("invalid GLB chunk extent")
            if kind == b"JSON":
                if at != 12 or length > MAX_GLTF_JSON:
                    raise ValueError("expected one bounded initial GLB JSON chunk")
                raw = stream.read(length)
                if len(raw) != length:
                    raise ValueError("truncated GLB JSON")
                try:
                    document = json.loads(raw)
                except (UnicodeDecodeError, RecursionError) as error:
                    raise ValueError("invalid GLB JSON") from error
            else:
                if kind == b"BIN\0":
                    if have_bin:
                        raise ValueError("duplicate GLB binary chunk")
                    have_bin = True
                stream.seek(length, 1)
            at += 8 + length
    if not isinstance(document, dict):
        raise ValueError("invalid or missing GLB document")
    asset = document.get("asset")
    if not isinstance(asset, dict) or asset.get("version") != "2.0":
        raise ValueError("expected GLB asset version 2.0")
    skins, nodes = document.get("skins"), document.get("nodes")
    if not isinstance(skins, list) or not skins or not isinstance(skins[0], dict):
        raise ValueError("missing first GLB skin")
    if not isinstance(nodes, list):
        raise ValueError("invalid GLB nodes")
    joints = skins[0].get("joints")
    if not isinstance(joints, list) or not 1 <= len(joints) <= MAX_BONES:
        raise ValueError("invalid first GLB skin joints")
    seen = set()
    names = []
    for joint in joints:
        if type(joint) is not int or not 0 <= joint < len(nodes):
            raise ValueError("GLB skin joint index out of bounds")
        if joint in seen:
            raise ValueError("duplicate GLB skin joint index")
        seen.add(joint)
        node = nodes[joint]
        if not isinstance(node, dict) or not isinstance(node.get("name"), str):
            raise ValueError("GLB skin joint missing a name")
        names.append(node["name"])
    return names


def load_rig(path, expected_glb=None):
    """Return validated bone metadata without modifying either input file.

    If expected_glb is supplied, every skin[0] joint name must match the
    native bone index order exactly. Native parent -1 denotes a root.
    """
    path = Path(path)
    size = path.stat().st_size
    if not 16 <= size <= MAX_RESOURCE:
        raise ValueError("invalid RSC8 resource size")
    with path.open("rb") as stream:
        header = stream.read(16)
        if len(header) != 16:
            raise ValueError("truncated RSC8 header")
        magic, version, virtword, physword = struct.unpack("<4sIII", header)
        if magic != b"RSC8" or version & 0xFF != 0x62:
            raise ValueError("expected decoded RSC8 version 0x62")
        virtual_size = virtword & 0x7FFFFFF0
        physical_size = physword & 0xFFFFFFF0
        if not SKELETON_SIZE <= virtual_size <= MAX_VIRTUAL:
            raise ValueError("invalid or excessive RSC8 virtual payload size")
        if size != 16 + virtual_size + physical_size:
            raise ValueError("RSC8 payload extent does not match decoded sizes")
        data = stream.read(virtual_size)
        if len(data) != virtual_size:
            raise ValueError("truncated RSC8 virtual payload")
    result = _find_skeleton(data)
    if expected_glb is not None:
        names = _glb_joint_names(expected_glb)
        if len(names) != result["bone_count"]:
            raise ValueError("GLB joint count does not match native skeleton")
        for bone, name in zip(result["bones"], names):
            if bone["name"] != name:
                raise ValueError(
                    f"GLB joint order mismatch at index {bone['index']}: "
                    f"expected {bone['name']!r}, found {name!r}"
                )
    return {
        "file": path.name,
        "version": version & 0xFF,
        "virtual_size": virtual_size,
        "physical_size": physical_size,
        "glb_joint_order_verified": expected_glb is not None,
        **result,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("--expected-glb", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(load_rig(args.reference, args.expected_glb), indent=2))
    except (OSError, ValueError) as error:
        parser.exit(2, f"Reference not accepted: {error}\n")
