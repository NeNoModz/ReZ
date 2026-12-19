"""Strict offline reader for experimental float and donor-packed fragments.

Only the root-chain inspector is shared with the builder. No encoder, GLB or
source geometry is used. Success does not verify runtime rendering or culling.
"""
import math
import struct

from native_resource import inspect_template


def _check(ok, message):
    if not ok:
        raise ValueError(message)


def _meshlets(data, budget):
    count, reserved, nt, nr = struct.unpack_from("<HHII", data)
    _check(count and reserved in (0,0x8000) and count <= nt <= count*128 and count <= nr <= count*128,
           "Invalid meshlet totals")
    _check(nt <= budget, "Triangle readback budget exceeded")
    tri_start = 12 + 16*count
    ref_start = tri_start + 4*nt
    required = ref_start + 2*nr
    _check(len(data) == ((required+3) & ~3) and not any(data[required:]),
           "Invalid meshlet payload extent or padding")
    triangles = []
    ref_base = tri_base = 0
    for i in range(count):
        packed, _, rlo, tlo = struct.unpack_from("<4H", data, 12 + i*16)
        _check(packed < 0x4000, "Unsupported meshlet count flags")
        nv, nf = 1 + (packed & 127), 1 + (packed >> 7)
        # A running sum preserves high bits across 16-bit start wraparound.
        _check(rlo == ref_base % 65536 and tlo == tri_base % 65536,
               "Meshlet starts disagree with packed counts")
        _check(ref_base+nv <= nr and tri_base+nf <= nt, "Meshlet range exceeds totals")
        refs = struct.unpack_from(f"<{nv}H", data, ref_start + 2*ref_base)
        used = set()
        for j in range(tri_base, tri_base+nf):
            word, = struct.unpack_from("<I", data, tri_start + 4*j)
            local = (word & 127, (word >> 7) & 127, word >> 14)
            _check(max(local) < nv, "Triangle index outside meshlet or unexpected high bits")
            used.update(local)
            triangles.append(tuple(refs[k] for k in local))
        _check(len(used) == nv, "Unreferenced meshlet vertex")
        ref_base += nv
        tri_base += nf
    _check((ref_base, tri_base) == (nr, nt), "Incomplete meshlet coverage")
    return triangles, count


def _streams(resource, geo, n, bones):
    decl = geo["decl"]
    start = geo["vertex_data"]
    data = memoryview(resource.physical)[start:start+geo["vertex_bytes"]]
    packed = resource.virtual[decl+0x104] == 0x10
    _check(len(data) == 128 + (24 if packed else 44)*n, "Vertex buffer length disagrees with indexed vertices")
    schema = ({0: ("positions", 0x10, "<Q"), 4: ("normals", 0x18, "<I"),
               28: ("uvs", 0x26, "<2h"), 20: ("joints", 0x1e, "<4B"),
               16: ("weights", 0x1c, "<4B")} if packed else
              {0: ("positions", 6, "<3f"), 4: ("normals", 6, "<3f"),
              28: ("uvs", 0x10, "<2f"), 20: ("joints", 0x0c, "<4H"),
               16: ("weights", 0x1c, "<4B")})
    streams, occupied = {}, []
    for slot in range(52):
        width = resource.virtual[decl+0xd0+slot]
        if slot not in schema:
            _check(not width, f"Unexpected active stream {slot}")
            continue
        name, fmt, layout = schema[slot]
        _check(width == struct.calcsize(layout) and resource.virtual[decl+0x104+slot] == fmt,
               f"Unexpected {name} format")
        offset = resource.u32(decl+slot*4)
        end = offset + width*n
        _check(128 <= offset and offset % 4 == 0 and end <= len(data), f"{name} outside vertex buffer")
        _check(all(end <= a or b <= offset for a, b in occupied), "Vertex streams overlap")
        occupied.append((offset, end))
        streams[name] = list(struct.iter_unpack(layout, data[offset:end]))
    if packed:
        for field, slot in ((0,0), (8,4), (12,28), (24,16), (32,20)):
            word, = struct.unpack_from("<I", data, field)
            _check((word >> 9)*4 == resource.u32(decl+slot*4),
                   "Packed header stream offset disagrees with declaration")
        origin = struct.unpack_from("<3f", data, 0x60)
        scale = struct.unpack_from("<3f", data, 0x70)
        _check(struct.unpack_from("<I",data,0x6c)[0] == 2 and
               all(math.isfinite(x) for x in origin+scale) and min(scale) >= 0,
               "Invalid packed position quantization")
        points = []
        for (q,) in streams["positions"]:
            fields = ((q >> 8) & 0xffffff, ((q >> 32) & 0xffff)*256 + (q & 255), q >> 48)
            f32 = lambda x: struct.unpack("<f",struct.pack("<f",x))[0]
            points.append(tuple(f32(f32(a*b)+c) for a,b,c in zip(fields,scale,origin)))
        streams["positions"] = points
        normals = []
        for (q,) in streams["normals"]:
            xyz = tuple(((q >> (10*k)) & 1023)/1023*2-1 for k in range(3))
            length = math.hypot(*xyz)
            _check(length > 0, "Degenerate packed normal")
            normals.append(tuple(x/length for x in xyz))
        streams["normals"] = normals
        streams["uvs"] = [tuple(v/8192 for v in row) for row in streams["uvs"]]
    for key in ("positions", "normals", "uvs"):
        _check(all(math.isfinite(x) for row in streams[key] for x in row), f"Nonfinite {key}")
    _check(all(abs(sum(x*x for x in row)-1) < 1e-4 for row in streams["normals"]),
           "Native normal is not unit length")
    for joints, weights in zip(streams["joints"], streams["weights"]):
        _check(sum(weights) == 255 and max(joints) < bones, "Invalid joint or weight")
    return streams


def readback(resource, bone_count=None):
    """Return geometry arrays in native order, retaining raw integer skin weights."""
    info = inspect_template(resource)
    bones = resource.u16(info["skeleton"]+0x6c)
    _check(0 < bones <= 32767 and bone_count in (None, bones), "Skeleton count mismatch")
    ranges = sorted((g[k+"_data"], g[k+"_data"]+g[k+"_bytes"])
                    for g in info["geometries"] for k in ("vertex", "meshlet"))
    _check(all(a[1] <= b[0] for a, b in zip(ranges, ranges[1:])), "Physical buffers overlap")
    geometries = []
    palette = None
    if resource.virtual[info["model"]+0x31] == 5:
        count = resource.u16(info["model"]+0x14)
        _check(1 <= count <= 256, "Invalid native skin palette count")
        at = resource.readv(info["model"]+0x28,count*4,4)
        hashes = list(struct.unpack_from(f"<{count}I",resource.virtual,at))
        _check(hashes == sorted(set(hashes)), "Invalid native skin hash order")
        bone_array = resource.readv(info["skeleton"]+0x28,bones*0x50,16)
        by_hash = {resource.u32(bone_array+i*0x50+0x1c): i for i in range(bones)}
        _check(len(by_hash) == bones and all(h in by_hash for h in hashes), "Unknown/ambiguous palette bone hash")
        palette = [by_hash[h] for h in hashes]
    vertices = triangles = 0
    for geo in info["geometries"]:
        start = geo["meshlet_data"]
        data = memoryview(resource.physical)[start:start+geo["meshlet_bytes"]]
        faces, count = _meshlets(data, 2_000_000-triangles)
        n = 1 + max(max(face) for face in faces)
        _check(n <= 65535 and vertices+n <= 1_000_000, "Vertex count exceeds readback limits")
        _check(len({v for face in faces for v in face}) == n, "Sparse vertex references")
        rows = _streams(resource, geo, n, bones)
        if palette is not None:
            resolved = []
            for js, ws in zip(rows["joints"], rows["weights"]):
                _check(all(j < len(palette) for j,w in zip(js,ws) if w), "Skin joint outside palette")
                resolved.append(tuple(palette[j] if w else 0 for j,w in zip(js,ws)))
            rows["joints"] = resolved
        bounds = tuple(tuple(fn(axis) for axis in zip(*rows["positions"])) for fn in (min, max))
        geometries.append(dict(**rows, triangles=faces, meshlet_count=count, bounds=bounds))
        vertices += n
        triangles += len(faces)
    union = tuple(tuple(fn(g["bounds"][which][axis] for g in geometries) for axis in range(3))
                  for which, fn in ((0, min), (1, max)))
    expected_boxes = [union] + [g["bounds"] for g in geometries] if len(geometries) > 1 else [union]
    for i, expected in enumerate(expected_boxes):
        values = struct.unpack_from("<8f", resource.virtual, info["bounds"] + i*32)
        for actual, bound in zip((values[:3], values[4:7]), expected):
            _check(all(math.isfinite(a) and abs(a-b) < 1e-5 for a, b in zip(actual, bound)),
                   "Model bounds disagree with geometry")
        _check(all(a <= b for a,b in zip(values[:3],expected[0]))
               and all(a >= b for a,b in zip(values[4:7],expected[1])),
               "Model bounds do not strictly enclose geometry")
    drawable = info["drawable"]
    for at, expected in ((drawable+0x30, union[0]), (drawable+0x40, union[1])):
        actual = struct.unpack_from("<3f", resource.virtual, at)
        _check(all(math.isfinite(a) and abs(a-b) < 1e-5 for a, b in zip(actual, expected)),
               "Drawable bounds disagree with geometry")
    x, y, z, radius = struct.unpack_from("<4f", resource.virtual, drawable+0x20)
    _check(all(math.isfinite(a) for a in (x,y,z,radius)) and radius > 0,
           "Invalid drawable sphere")
    farthest = math.sqrt(sum(max(abs(a-lo), abs(a-hi))**2
                             for a, lo, hi in zip((x,y,z), union[0], union[1])))
    _check(farthest <= radius+1e-5, "Drawable sphere does not enclose geometry bounds")
    return dict(geometries=geometries, bone_count=bones, vertex_count=vertices,
                triangle_count=triangles, game_ready=False)
