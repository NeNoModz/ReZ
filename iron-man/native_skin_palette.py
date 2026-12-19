"""Offline model-local skin palettes using stored native bone name hashes.

The upstream reader resolves model-relative slots by these identifiers. This
does not establish which flags or additional metadata a runtime wearable needs.
"""
import math


def _rig_hashes(rig):
    bones = rig.get("bones") if isinstance(rig, dict) else None
    if not isinstance(bones, (tuple, list)) or not 1 <= len(bones) <= 32767:
        raise ValueError("Expected native skeleton bones")
    if rig.get("bone_count", len(bones)) != len(bones):
        raise ValueError("Skeleton count mismatch")
    hashes = []
    seen = set()
    for index, bone in enumerate(bones):
        if not isinstance(bone, dict) or bone.get("index", index) != index:
            raise ValueError("Skeleton is out of native index order")
        value = bone.get("name_hash")
        if type(value) is not int or not 0 <= value <= 0xffffffff:
            raise ValueError("Expected a stored u32 bone name hash")
        if value in seen:
            raise ValueError("Native bone name hash collision")
        hashes.append(value)
        seen.add(value)
    return hashes


def resolve_palette(hashes, rig):
    """Return native indices in palette order, rejecting unknown or duplicate entries."""
    by_hash = {h: i for i, h in enumerate(_rig_hashes(rig))}
    result = []
    previous = -1
    for value in hashes:
        if len(result) >= 256 or type(value) is not int or value <= previous or value not in by_hash:
            raise ValueError("Expected at most 256 strictly increasing known bone hashes")
        result.append(by_hash[value])
        previous = value
    if not result:
        raise ValueError("Empty bone palette")
    return result


def build_palette(rig, joint_rows, weight_rows):
    """Map four-lane rows to byte slots without changing or quantizing weights."""
    hashes = _rig_hashes(rig)
    used, rows = set(), []
    for joints, weights in zip(joint_rows, weight_rows, strict=True):
        if not isinstance(joints, (list, tuple, bytes)) or len(joints) != 4:
            raise ValueError("Expected four joint indices")
        if not isinstance(weights, (list, tuple, bytes)) or len(weights) != 4:
            raise ValueError("Expected four skin weights")
        if any(type(j) is not int or not 0 <= j < len(hashes) for j in joints):
            raise ValueError("Joint outside native skeleton")
        if any(type(w) not in (float, int) or w < 0 or
               (type(w) is float and not math.isfinite(w)) for w in weights) or not any(weights):
            raise ValueError("Expected finite nonnegative weights with a positive sum")
        row = tuple(j if w else None for j, w in zip(joints, weights))
        used.update(j for j in row if j is not None)
        if len(used) > 256:
            raise ValueError("More than 256 weighted bones")
        rows.append(row)
    if not rows:
        raise ValueError("No skin rows")
    native = sorted(used, key=hashes.__getitem__)
    slots = {j: slot for slot, j in enumerate(native)}
    return {"hashes": [hashes[j] for j in native], "native_indices": native,
            "joint_rows": [tuple(0 if j is None else slots[j] for j in row) for row in rows]}
