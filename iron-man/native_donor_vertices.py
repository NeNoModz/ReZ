"""Experimental packed body streams. Header links are observations, not runtime proof."""
import struct

from native_vertices import encode_vertices


# Declaration slot, size, format, byte offset of linked word in the physical header.
_LAYOUT = ((0, 8, 0x10, 0), (4, 4, 0x18, 8), (16, 4, 0x1c, 0x18),
           (20, 4, 0x1e, 0x20), (28, 4, 0x26, 0x0c))
_LIMITS = (0xffffff, 0xffffff, 0xffff)


def _check_source(header, declaration, count):
    if not isinstance(header, bytes) or len(header) != 128:
        raise ValueError("Expected 128-byte donor header")
    if not isinstance(declaration, bytes) or len(declaration) != 0x13c:
        raise ValueError("Expected 316-byte donor declaration")
    if type(count) is not int or not 1 <= count <= 65535:
        raise ValueError("Invalid donor vertex count")
    count_flags = struct.unpack_from('<I', declaration, 0x138)[0]
    if count_flags >> 10 != count:
        raise ValueError("Donor declaration vertex count mismatch")
    if struct.unpack_from('<I', header, 0x6c)[0] != 2:
        raise ValueError("Only donor position order 2 is supported")
    formats = {slot: (size, fmt) for slot, size, fmt, _ in _LAYOUT}
    for slot in range(52):
        if (declaration[208+slot], declaration[260+slot]) != formats.get(slot, (0, 0)):
            raise ValueError("Unexpected donor stream format")
    slots = {}
    offset = 128
    for slot, size, _, link in _LAYOUT:
        if struct.unpack_from('<I', declaration, slot*4)[0] != offset:
            raise ValueError("Donor stream offset inconsistent with vertex count")
        slots[offset] = slot
        if (struct.unpack_from('<I', header, link)[0] >> 8) * 2 != offset:
            raise ValueError("Donor header link inconsistent with declaration")
        offset += count * size

    # Several header entries can point to the same stream. Offsets use two-byte units.
    links = []
    for link in range(0, 0x5c, 4):
        word = struct.unpack_from('<I', header, link)[0]
        if word:
            slot = slots.get((word >> 8) * 2)
            if slot is None:
                raise ValueError("Unknown donor header stream offset")
            links.append((link, slot, word & 0xff))
    return count_flags & 0x3ff, links


def _positions(data, positions):
    # Quantize against the actual stored float32 parameters.
    axes = list(zip(*positions))
    struct.pack_into('<3f', data, 0x60, *map(min, axes))
    origin = struct.unpack_from('<3f', data, 0x60)
    scales = [(max(axis)-min(axis))/limit if max(axis) != min(axis) else 1.0
              for axis, limit in zip(axes, _LIMITS)]
    struct.pack_into('<3f', data, 0x70, *scales)
    scales = struct.unpack_from('<3f', data, 0x70)
    if min(scales) <= 0:
        raise ValueError("Position scale underflow")
    for row in positions:
        x, y, z = (min(limit, max(0, round((v-o)/s)))
                   for v, o, s, limit in zip(row, origin, scales, _LIMITS))
        data.extend(struct.pack('<Q', (y & 255) | x << 8 | (y >> 8) << 32 | z << 48))


def encode_donor_vertices(positions, normals, uvs, joints, weights, header: bytes,
                          declaration: bytes, source_vertex_count: int):
    """Encode already palette-local joints using the observed body declaration."""
    flags, links = _check_source(header, declaration, source_vertex_count)
    positions, uvs, joints = list(positions), list(uvs), list(joints)
    # Reuse float writer validation, unit normals and deterministic weight rounding.
    raw = encode_vertices(positions, normals, uvs, joints, weights, bytes(128))
    if any(j > 255 for row in joints for j in row):
        raise ValueError("Local joint outside uint8 range")
    n = len(positions)
    data, decl = bytearray(header), bytearray(declaration)
    struct.pack_into('<I', decl, 0x138, (n << 10) | flags)
    offsets = {}
    start = 128
    for slot, size, _, _ in _LAYOUT:
        offsets[slot] = start
        struct.pack_into('<I', decl, slot*4, start)
        start += size*n
    for link, slot, tag in links:
        struct.pack_into('<I', data, link, (offsets[slot] // 2 << 8) | tag)

    _positions(data, positions)
    buf, streams = raw['data'], raw['stream_offsets']
    for i in range(n):
        normal = struct.unpack_from('<3f', buf, streams[4]+12*i)
        # Bits 30..31 are unverified and left zero.
        packed = sum(round((v+1)*511.5) << (10*k) for k, v in enumerate(normal))
        data.extend(struct.pack('<I', packed))
    data.extend(buf[streams[16]:streams[20]])
    data.extend(buf[streams[20]:streams[28]:2])  # low bytes of validated u16 lanes
    for uv in uvs:
        pair = [round(v*8192) for v in uv]
        if any(v < -32768 or v > 32767 for v in pair):
            raise ValueError("UV outside signed 16-bit range")
        data.extend(struct.pack('<2h', *pair))
    return dict(data=bytes(data), declaration=bytes(decl), count_units=len(data)//4,
                stream_offsets=offsets, vertex_count=n, header_linkage_checked=True,
                normal_high_bits_verified=False, game_ready=False)
