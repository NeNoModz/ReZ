"""Experimental native float vertex streams; donor header semantics unverified."""
import math
import struct


def _floats(row, count, label):
    if len(row) != count or any(type(v) not in (int, float) or not math.isfinite(v) for v in row):
        raise ValueError(label + ' must contain finite numbers')
    try:
        struct.pack('<'+'f'*count, *row)
    except (OverflowError, struct.error) as error:
        raise ValueError(label + ' exceeds float32') from error
    return list(row)


def encode_vertices(positions, normals, uvs, joints, weights, header):
    """Encode separate streams and a declaration, preserving a donor header.

    Joint and weight rows each contain four influences. Nonnegative weights
    are normalized then quantized deterministically to a sum of 255.
    """
    rows = [list(value) for value in (positions, normals, uvs, joints, weights)]
    positions, normals, uvs, joints, weights = rows
    n = len(positions)
    if not 1 <= n <= 65535 or any(len(value) != n for value in rows):
        raise ValueError('streams require equal lengths of 1..65535')
    if not isinstance(header, bytes) or len(header) != 128:
        raise ValueError('donor header must be 128 bytes')
    streams = {0: bytearray(), 4: bytearray(), 16: bytearray(), 20: bytearray(), 28: bytearray()}
    for p, normal, uv, joint, weight in zip(*rows):
        p = _floats(p, 3, 'position')
        normal = _floats(normal, 3, 'normal')
        length = math.hypot(*normal)
        if not length:
            raise ValueError('normal must be nonzero')
        normal = [v/length for v in normal]
        uv = _floats(uv, 2, 'uv')
        if len(joint) != 4 or any(type(v) is not int or not 0 <= v <= 65535 for v in joint):
            raise ValueError('joints require four u16 indices')
        if len(weight) != 4 or any(type(v) not in (int, float) or not math.isfinite(v) or v < 0 for v in weight):
            raise ValueError('weights require four finite nonnegative numbers')
        maximum = max(weight)
        if maximum <= 0:
            raise ValueError('weights must have a positive sum')
        # Scaling first avoids overflow for finite large weights.
        scaled = [v/maximum for v in weight]
        total = sum(scaled)
        exact = [v/total*255 for v in scaled]
        quantized = [math.floor(v) for v in exact]
        remainder = 255-sum(quantized)
        for i in sorted(range(4), key=lambda i: (-(exact[i]-quantized[i]), i))[:remainder]:
            quantized[i] += 1
        joint = [v if quantized[i] else 0 for i, v in enumerate(joint)]
        streams[0].extend(struct.pack('<3f', *p))
        streams[4].extend(struct.pack('<3f', *normal))
        streams[16].extend(bytes(quantized))
        streams[20].extend(struct.pack('<4H', *joint))
        streams[28].extend(struct.pack('<2f', *uv))
    declaration = bytearray(0x13c)
    struct.pack_into('<I', declaration, 0x138, n << 10)
    for slot in range(52):
        struct.pack_into('<I', declaration, slot*4, 128)
    data = bytearray(header)
    offsets = {}
    for slot, size, fmt in [(0,12,6),(4,12,6),(16,4,0x1c),(20,8,0x0c),(28,8,0x10)]:
        offsets[slot] = len(data)
        struct.pack_into('<I', declaration, slot*4, len(data))
        declaration[0xd0+slot] = size
        declaration[0x104+slot] = fmt
        data.extend(streams[slot])
    return {'data': bytes(data), 'declaration': bytes(declaration),
            'vertex_count': n, 'count_units': len(data)//4, 'stream_offsets': offsets,
            'header_verified': False, 'game_ready': False}
