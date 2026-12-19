"""Experimental decoded-resource meshlet encoding; runtime culling is unverified.

The layout follows vicerpf commit 8577dd196c24e49135ab8790611a69ed57ecb6da
model.rs. Its reader ignores triangle high bits; those remain zero here.
"""
import math
import struct

# modeledit.rs UNSET: observed absent centre/cone values, not a proven runtime flag.
NO_CULL_VALUES = bytes.fromhex('ff f7 7f 00 ff 07 00 00')


def encode_meshlets(positions, triangles, reserved_flags=0):
    """Preserve triangle order and greedily partition into bounded meshlets.

    Positions are validated but no culling centre/cone is generated. The result
    is for experimental native round trips, never proof of runtime validity.
    """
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
    records = bytearray()
    triangle_data = bytearray()
    reference_data = bytearray()
    first_ref = first_tri = 0
    metadata = []
    for refs, tris in groups:
        # Radius zero accompanies the observed absent-culling sentinel. Neither
        # this nor a radius around an unknown centre establishes safe culling.
        records.extend(struct.pack('<4H', (len(tris)-1) << 7 | (len(refs)-1), 0,
                                   first_ref & 65535, first_tri & 65535))
        records.extend(NO_CULL_VALUES)
        triangle_data.extend(struct.pack('<' + 'I'*len(tris), *tris))
        reference_data.extend(struct.pack('<' + 'H'*len(refs), *refs))
        metadata.append({'first_reference': first_ref, 'first_triangle': first_tri,
                         'vertex_count': len(refs), 'triangle_count': len(tris)})
        first_ref += len(refs)
        first_tri += len(tris)
    triangle_offset = 12 + len(records)
    reference_offset = triangle_offset + len(triangle_data)
    data = struct.pack('<HHII', len(groups), reserved_flags, ntri, nref) + records + triangle_data + reference_data
    return {'data': bytes(data), 'meshlet_count': len(groups), 'triangle_count': ntri,
            'reference_count': nref, 'records_offset': 12,
            'triangles_offset': triangle_offset, 'references_offset': reference_offset,
            'meshlets': metadata, 'culling_valid': False, 'game_ready': False,
            'triangle_high_bits_verified': False}
