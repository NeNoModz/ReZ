"""Offline decoded 0x62 fragment experiments. No runtime page or material authoring.

Virtual offsets exclude the 16-byte header. Physical offsets are relative to
the physical arena, so expanding the virtual arena leaves physical pointers intact.
"""
from pathlib import Path
import struct

VIRTUAL_BASE = 0x50000000
PHYSICAL_BASE = 0x60000000
MAX_VIRTUAL = 32 << 20
MAX_PHYSICAL = 256 << 20
HEADER = struct.Struct("<4sIII")


def _require(ok, reason):
    if not ok:
        raise ValueError(reason)


def _range(data, offset, size, alignment=1):
    _require(alignment > 0 and offset >= 0 and offset % alignment == 0
             and size > 0 and offset + size <= len(data),
             f"Invalid arena range {offset:#x}+{size:#x}, alignment {alignment}")


def _sizes(header):
    _require(len(header) == HEADER.size, "Short RSC8 header")
    magic, version, vword, pword = HEADER.unpack(header)
    _require(magic == b"RSC8" and version & 255 == 0x62, "Expected decoded RSC8 version 0x62")
    v, p = vword & 0x7ffffff0, pword & 0xfffffff0
    _require(0 < v <= MAX_VIRTUAL and 0 < p <= MAX_PHYSICAL, "Invalid RSC8 arena sizes")
    return v, p


class Resource:
    @classmethod
    def read(cls, path):
        with Path(path).open("rb") as stream:
            header = stream.read(HEADER.size)
            v, p = _sizes(header)
            stream.seek(0, 2)
            _require(stream.tell() == HEADER.size + v + p, "RSC8 payload size mismatch")
            stream.seek(HEADER.size)
            return cls(header, stream.read(v), stream.read(p))

    def __init__(self, header, virtual, physical):
        _require(_sizes(header) == (len(virtual), len(physical)), "RSC8 payload size mismatch")
        self.header = bytes(header)
        self._v, self._p = bytes(virtual), bytes(physical)
        self.virtual, self.physical = bytearray(virtual), bytearray(physical)
        self._allowed = []

    def u16(self, at):
        _range(self.virtual, at, 2)
        return struct.unpack_from("<H", self.virtual, at)[0]

    def u32(self, at):
        _range(self.virtual, at, 4)
        return struct.unpack_from("<I", self.virtual, at)[0]

    def _pointer(self, field, base, arena, size, alignment):
        _range(self.virtual, field, 8, 8)
        offset = struct.unpack_from("<Q", self.virtual, field)[0] - base
        _range(arena, offset, size, alignment)
        return offset

    def readv(self, field, size=1, alignment=8):
        return self._pointer(field, VIRTUAL_BASE, self.virtual, size, alignment)

    def readp(self, field, size=1, alignment=8):
        return self._pointer(field, PHYSICAL_BASE, self.physical, size, alignment)

    @staticmethod
    def _append(arena, data, limit, base):
        start = len(arena)
        _require(isinstance(data, (bytes, bytearray)) and data and start % 16 == 0
                 and start + len(data) <= limit, "Invalid or oversized arena append")
        arena.extend(data)
        arena.extend(bytes(-len(arena) % 16))
        return base + start

    def append_virtual(self, data):
        return self._append(self.virtual, data, MAX_VIRTUAL, VIRTUAL_BASE)

    def append_physical(self, data):
        return self._append(self.physical, data, MAX_PHYSICAL, PHYSICAL_BASE)

    def allow_patch(self, offset, length):
        """Explicitly permit a field within the original virtual prefix."""
        _range(self._v, offset, length)
        self._allowed.append((offset, offset + length))

    def patch_virtual(self, offset, data):
        _range(self.virtual, offset, len(data))
        end = offset + len(data)
        _require(offset >= len(self._v) or any(a <= offset and end <= b for a, b in self._allowed),
                 "Virtual patch outside allowlist")
        self.virtual[offset:end] = data

    def serialize(self):
        v, p = len(self.virtual), len(self.physical)
        _require(len(self._v) <= v <= MAX_VIRTUAL and len(self._p) <= p <= MAX_PHYSICAL
                 and v % 16 == p % 16 == 0, "Invalid arena size")
        _require(self.physical.startswith(self._p), "Original physical data changed")
        cursor = 0
        for start, end in sorted(self._allowed + [(len(self._v), len(self._v))]):
            if start > cursor:
                _require(self.virtual[cursor:start] == self._v[cursor:start],
                         "Virtual prefix changed outside allowlist")
            cursor = max(cursor, end)
        magic, version, vw, pw = HEADER.unpack(self.header)
        header = HEADER.pack(magic, version, v | (vw & 0x8000000f), p | (pw & 15))
        return b"".join((header, self.virtual, self.physical))


def _geometry(r, field):
    g = r.readv(field, 0x50, 16)
    vb = r.readv(g + 8, 0x50, 16)
    decl = r.readv(vb + 0x40, 0x13c, 16)
    wrapper = r.readv(g + 0x40, 16)
    ml = r.readv(wrapper, 0x40, 16)

    def data(buffer):
        length = r.u32(buffer + 8) * (r.u16(buffer + 12) & 0xfff)
        return r.readp(buffer + 0x18, length), length

    vd, vs = data(vb)
    md, ms = data(ml)
    _require(ms >= 12, "Truncated meshlet header")
    return dict(geometry=g, vb=vb, decl=decl, meshletwrapper=wrapper, meshletbuffer=ml,
                vertex_data=vd, vertex_bytes=vs, meshlet_data=md, meshlet_bytes=ms,
                inline_vertex_header=(g+0x98 <= len(r.virtual) and
                    r.virtual[g+0x50:g+0x98] == r.virtual[vb:vb+0x48]))


def inspect_template(resource):
    """Follow the fragment root only. This deliberately accepts one model in one LOD."""
    r = resource
    pages = r.readv(8, 16)
    drawable = r.readv(0x18, 0x90, 16)
    skeleton = r.readv(drawable + 0x18, 0x70, 16)
    sg = r.readv(drawable + 0x10, 0x20, 16)
    shaders = r.u16(sg + 0x18)
    _require(0 < shaders <= 1024, "Invalid shader count")
    shader_array = r.readv(sg + 0x10, 8 * shaders)
    for i in range(shaders):
        r.readv(shader_array + 8 * i, 0x28)
    models = r.readv(drawable + 0x50, 16)
    _require(not any(r.virtual[drawable+0x58:drawable+0x70]), "Additional LODs unsupported")
    _require(r.u16(models + 8) == r.u16(models + 10) == 1, "Expected one model")
    array = r.readv(models, 8)
    m = r.readv(array, 0x40, 16)
    mode = r.virtual[m+0x31] & 0x34
    _require(mode in (0, 4), "Unsupported model palette flags")
    if mode == 4:
        palette_count = r.u16(m+0x14)
        _require(1 <= palette_count <= 256, "Invalid model palette size")
        r.readv(m+0x28,palette_count*4,4)
    count = r.u16(m + 0x36)
    _require(1 <= count <= 1024 and count == r.u16(m+0x10) == r.u16(m+0x12),
             "Inconsistent geometry count")
    ga = r.readv(m + 8, 8 * count)
    bounds = r.readv(m + 0x18, 32 * (1 if count == 1 else count + 1))
    shader_map = r.readv(m + 0x20, count * 2, 2)
    geos = []
    for i in range(count):
        _require(r.u16(shader_map + 2*i) < shaders, "Shader index out of bounds")
        geos.append(_geometry(r, ga + 8*i))
    return dict(drawable=drawable, skeleton=skeleton, model_list=models, model_array=array,
                model=m, geometry_array=ga, geometry_count=count, geometries=geos,
                shader_group=sg, shader_count=shaders, shader_map=shader_map, bounds=bounds,
                page_info=pages, virtual_pages=r.virtual[pages+8], physical_pages=r.virtual[pages+9],
                runtime_page_valid=False, material_valid=False, game_ready=False, **geos[0])
