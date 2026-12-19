"""Experimental decoded-resource meshlet encoding; runtime culling is unverified.

The layout follows vicerpf commit 8577dd196c24e49135ab8790611a69ed57ecb6da
model.rs. Its reader ignores triangle high bits; those remain zero here.
"""
import math
import struct

# modeledit.rs UNSET: observed absent centre/cone values, not a proven runtime flag.
NO_CULL_VALUES = bytes.fromhex('ff f7 7f 00 ff 07 00 00')


def _sphere(positions, refs, margin):
    # Grid and radius layout from OpenSix Gta6GeometryWriter.cs (0c3b4f98).
    points = [positions[i] for i in refs]
    grid = []
    for axis in zip(*points):
        mid = min(axis) / 2 + max(axis) / 2
        grid.append(round(max(-2048, min(2047, mid * 16 - 0.5))))
    center = tuple((q + 0.5) / 16 for q in grid)
    reach = max(0.001, max(math.dist(center, p) for p in points) + margin)
    if not math.isfinite(reach) or reach > 65504:
        raise ValueError('meshlet radius exceeds finite binary16')
    half = struct.pack('<e', reach)
    if struct.unpack('<e', half)[0] < reach:
        bits, = struct.unpack('<H', half)
        half = struct.pack('<H', bits + 1)
    x, y, z = (q + 2048 for q in grid)
    return center, struct.unpack('<e', half)[0], x | (y << 12), z


def encode_meshlets(positions, triangles, reserved_flags=0, sphere_mode=False, sphere_margin=0):
    """Preserve triangle order and greedily partition into bounded meshlets.

    Sphere mode writes conservative bounds, leaving cone bits zero. The result
    is for experimental native round trips, never proof of runtime validity.
    """
    if not isinstance(sphere_margin, (int, float)) or not 0 <= sphere_margin <= 65504:
        raise ValueError('invalid sphere margin')
    positions = list(positions)
    if type(reserved_flags) is not int or reserved_flags not in (0, 0x8000):
        raise ValueError('unsupported meshlet header flags')
    if not 1 <= len(positions) <= 65535:
        raise ValueError('geometry requires 1..65535 vertices')
    for p in positions:
        if len(p) != 3 or not all(isinstance(x, (int, float)) and math.isfinite(x) for x in p):
            raise ValueError('positions must be finite triples')
    groups = []
    refs, local, packed = [], {}, []
    for triangle in triangles:
        t = tuple(triangle)
        if len(t) != 3 or any(type(i) is not int or not 0 <= i < len(positions) for i in t):
            raise ValueError('triangle must contain three valid integer indices')
        if packed and (len(packed) == 128 or len(local) + len(set(t) - local.keys()) > 128):
            groups.append((refs, packed))
            refs, local, packed = [], {}, []
        indices = []
        for i in t:
            if i not in local:
                local[i] = len(refs)
                refs.append(i)
            indices.append(local[i])
        packed.append(indices[0] | indices[1] << 7 | indices[2] << 14)
    if packed:
        groups.append((refs, packed))
    if not groups:
        raise ValueError('geometry requires at least one triangle')
    if len(groups) > 65535:
        raise ValueError('meshlet count exceeds u16')
    ntri = sum(len(t) for _, t in groups)
    nref = sum(len(r) for r, _ in groups)
    if max(ntri, nref) > 0xffffffff:
        raise ValueError('meshlet totals exceed u32')
    if sphere_mode and ntri > 65535:
        raise ValueError('triangle count exceeds u16')
    if sphere_mode and nref > 131071:
        raise ValueError('reference count exceeds 17 bits')
    records = bytearray()
    triangle_data = bytearray()
    reference_data = bytearray()
    first_ref = first_tri = 0
    metadata = []
    for refs, tris in groups:
        counts = (len(tris)-1) << 7 | (len(refs)-1)
        info = {'first_reference': first_ref, 'first_triangle': first_tri,
                'vertex_count': len(refs), 'triangle_count': len(tris)}
        if sphere_mode:
            center, radius, xy, z = _sphere(positions, refs, sphere_margin)
            info.update(sphere_center=center, sphere_radius=radius)
            counts |= (first_ref >> 16) << 14
            records.extend(struct.pack('<HeHHII', counts, radius, first_ref & 65535,
                                       first_tri, xy, z))
        else:
            records.extend(struct.pack('<4H', counts, 0, first_ref & 65535, first_tri & 65535))
            records.extend(NO_CULL_VALUES)
        triangle_data.extend(struct.pack('<' + 'I'*len(tris), *tris))
        reference_data.extend(struct.pack('<' + 'H'*len(refs), *refs))
        metadata.append(info)
        first_ref += len(refs)
        first_tri += len(tris)
    triangle_offset = 12 + len(records)
    reference_offset = triangle_offset + len(triangle_data)
    data = struct.pack('<HHII', len(groups), reserved_flags, ntri, nref) + records + triangle_data + reference_data
    if sphere_mode:
        data += bytes(-len(data) % 16)
    return {'culling_spheres_written': sphere_mode, 'data': bytes(data), 'meshlet_count': len(groups), 'triangle_count': ntri,
            'reference_count': nref, 'records_offset': 12,
            'triangles_offset': triangle_offset, 'references_offset': reference_offset,
            'meshlets': metadata, 'culling_valid': False, 'game_ready': False,
            'triangle_high_bits_verified': False}
