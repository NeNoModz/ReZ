"""Experimental GLB -> decoded RSC8 geometry writer. OFFLINE STUDY ONLY.

No archive, executable, installer or loader operations are supported. This
retains a private template's identity, shader and unresolved runtime metadata;
the output must never be installed as a replacement game resource.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import struct

from check_prepared import Accessors
from game_rig import load_rig
from inspect_suit import read_document
from native_mesh import encode_meshlets
from native_resource import Resource, inspect_template
from native_vertices import encode_vertices

MAX_PART_VERTICES = 60000
MAX_PART_TRIANGLES = 43690  # <=131071 meshlet references even with no sharing


def require(ok, message):
    if not ok:
        raise ValueError(message)


def product(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]


def identity():
    return [[float(i == j) for j in range(4)] for i in range(4)]


def node_matrix(node):
    if "matrix" in node:
        require(not any(k in node for k in ("translation", "rotation", "scale")), "Mixed GLB matrix/TRS")
        values = node["matrix"]
        require(len(values) == 16, "Invalid node matrix")
        result = [[values[j*4+i] for j in range(4)] for i in range(4)]
    else:
        x, y, z, w = node.get("rotation", (0, 0, 0, 1))
        require(abs(x*x+y*y+z*z+w*w-1) < .002, "Invalid joint quaternion")
        norm = math.sqrt(x*x+y*y+z*z+w*w)
        x, y, z, w = (v/norm for v in (x, y, z, w))
        scale, translation = node.get("scale", (1, 1, 1)), node.get("translation", (0, 0, 0))
        result = [[1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w), translation[0]],
                  [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w), translation[1]],
                  [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y), translation[2]], [0, 0, 0, 1]]
        for i in range(3):
            for j in range(3):
                result[i][j] *= scale[j]
    require(all(math.isfinite(x) for row in result for x in row), "Non-finite node transform")
    return result


def matrix_error(a, b):
    return max(abs(a[i][j] - b[i][j]) for i in range(4) for j in range(4))


def native_point(point):
    # glTF Y-up -> the decoded resource's Z-up. Input mesh nodes must be identity.
    return (point[0], -point[2], point[1])


def world_nodes(doc):
    nodes, worlds = doc["nodes"], {}
    require(0 < len(nodes) <= 16384, "Invalid node count")
    stack = [(i, identity()) for i in doc["scenes"][doc.get("scene", 0)]["nodes"]]
    while stack:
        index, parent = stack.pop()
        require(type(index) is int and 0 <= index < len(nodes) and index not in worlds,
                "Invalid or multiply parented node graph")
        worlds[index] = product(parent, node_matrix(nodes[index]))
        stack.extend((i, worlds[index]) for i in nodes[index].get("children", []))
    return worlds


def load_parts(path, rig):
    doc, binary_size, _, digest = read_document(Path(path))
    require(binary_size is not None and doc.get("asset", {}).get("version") == "2.0", "Expected embedded GLB 2")
    require(not doc.get("animations") and not doc.get("extensionsRequired"), "Bake animations/extensions before import")
    skin, = doc["skins"]
    nodes, worlds = doc["nodes"], world_nodes(doc)
    joint_nodes = skin["joints"]
    require(len(set(joint_nodes)) == len(joint_nodes) == rig["bone_count"], "Skin joint count differs from template")
    native_by_name = {b["name"]: b for b in rig["bones"]}
    names = [nodes[i]["name"] for i in joint_nodes]
    require(set(names) == set(native_by_name) and len(set(names)) == len(names), "Joint names differ from native rig")
    native_order = [native_by_name[n]["index"] for n in names]
    axis = [[1, 0, 0, 0], [0, 0, 1, 0], [0, -1, 0, 0], [0, 0, 0, 1]]
    inverse_axis = [list(row) for row in zip(*axis)]
    native_world = []
    for bone in rig["bones"]:
        local = node_matrix(bone)
        world = product(native_world[bone["parent"]], local) if bone["parent"] >= 0 else local
        native_world.append(world)
    binary = Accessors(path, doc)

    def read(index, kind, types):
        require(type(index) is int and 0 <= index < len(doc["accessors"]), "Accessor index out of range")
        a = doc["accessors"][index]
        require(a["type"] == kind and a["componentType"] in types and not a.get("normalized", False), "Unsupported accessor type")
        require(type(a.get("byteOffset", 0)) is int and a.get("byteOffset", 0) >= 0, "Negative accessor offset")
        view = doc["bufferViews"][a["bufferView"]]
        require(type(view.get("byteOffset", 0)) is int and view.get("byteOffset", 0) >= 0
                and type(view["byteLength"]) is int and view["byteLength"] > 0, "Invalid buffer view")
        return binary.read(index)

    inverse_binds = read(skin["inverseBindMatrices"], "MAT4", (5126,))
    require(len(inverse_binds) == len(names), "Inverse bind count differs")
    for index, native_index, inverse in zip(joint_nodes, native_order, inverse_binds):
        require(index in worlds, "Unreachable skin joint")
        expected = product(product(axis, native_world[native_index]), inverse_axis)
        require(matrix_error(worlds[index], expected) < 1e-4, "GLB joint transform differs from template")
        inverse_matrix = [[inverse[j*4+i] for j in range(4)] for i in range(4)]
        require(matrix_error(product(worlds[index], inverse_matrix), identity()) < 1e-4,
                "Inverse bind does not match native reference")
    parts, total_vertices, total_triangles = [], 0, 0
    for ni, world in worlds.items():
        node = nodes[ni]
        if "mesh" not in node:
            continue
        require(matrix_error(world, identity()) < 1e-6 and node.get("skin") == 0,
                "Bake mesh object transforms and bind to the native rig before import")
        mesh = doc["meshes"][node["mesh"]]
        for pi, primitive in enumerate(mesh["primitives"]):
            require(primitive.get("mode", 4) == 4 and not primitive.get("targets")
                    and not primitive.get("extensions"), "Only plain triangles are supported")
            attrs = primitive["attributes"]
            require(set(attrs) <= {"POSITION", "NORMAL", "TEXCOORD_0", "JOINTS_0", "WEIGHTS_0"},
                    "Unsupported vertex streams would be lost")
            positions = [native_point(p) for p in read(attrs["POSITION"], "VEC3", (5126,))]
            normals = [native_point(p) for p in read(attrs["NORMAL"], "VEC3", (5126,))]
            uvs = read(attrs["TEXCOORD_0"], "VEC2", (5126,))
            weights = read(attrs["WEIGHTS_0"], "VEC4", (5126,))
            source_joints = read(attrs["JOINTS_0"], "VEC4", (5121, 5123))
            require(all(len(rows) == len(positions) for rows in (normals, uvs, weights, source_joints)), "Mismatched vertex counts")
            require(all(0 <= j < len(native_order) for row in source_joints for j in row), "Joint index outside skin")
            joints = [tuple(native_order[j] for j in row) for row in source_joints]
            flat = [i[0] for i in read(primitive["indices"], "SCALAR", (5121, 5123, 5125))]
            require(len(flat) % 3 == 0 and flat and max(flat) < len(positions), "Invalid triangle indices")
            triangles = list(zip(flat[::3], flat[1::3], flat[2::3]))
            total_vertices += len(positions)
            total_triangles += len(triangles)
            require(total_vertices <= 2_000_000 and total_triangles <= 4_000_000, "Study asset exceeds limits")
            parts.extend(split_part(dict(name=node.get("name", str(ni)), primitive=pi,
                                         material=primitive.get("material"), positions=positions,
                                         normals=normals, uvs=uvs, joints=joints, weights=weights,
                                         triangles=triangles)))
    require(0 < len(parts) <= 1024, "Invalid geometry count")
    return parts, doc.get("materials", []), digest


def split_part(part, limit=MAX_PART_VERTICES):
    """Partition at triangle boundaries with deterministic first-use vertices."""
    require(3 <= limit <= 65535, "Invalid geometry vertex limit")
    remap, used, triangles, result = {}, [], [], []

    def flush():
        output = {k: part[k] for k in ("name", "primitive", "material")}
        output.update({k: [part[k][i] for i in used] for k in ("positions", "normals", "uvs", "joints", "weights")})
        output["triangles"] = list(triangles)
        result.append(output)

    for triangle in part["triangles"]:
        if triangles and (len(triangles) == MAX_PART_TRIANGLES or
                          len(remap) + len(set(triangle) - remap.keys()) > limit):
            flush()
            remap, used, triangles = {}, [], []
        local = []
        for index in triangle:
            if index not in remap:
                remap[index] = len(used)
                used.append(index)
            local.append(remap[index])
        triangles.append(tuple(local))
    if triangles:
        flush()
    return result


def box(positions):
    return tuple(min(p[i] for p in positions) for i in range(3)), tuple(max(p[i] for p in positions) for i in range(3))


def box_bytes(bounds):
    lo, hi = bounds
    return struct.pack("<8f", *lo, lo[0], *hi, hi[0])


def f32(value):
    return struct.unpack("<f",struct.pack("<f",value))[0]


def outward_float(value, direction):
    """One float32 step beyond a rounded endpoint, including signed zero."""
    rounded = f32(value)
    bits, = struct.unpack("<I",struct.pack("<f",rounded))
    if rounded == 0:
        bits = 1 if direction > 0 else 0x80000001
    else:
        bits += 1 if (rounded > 0) == (direction > 0) else -1
    result = struct.unpack("<f",struct.pack("<I",bits))[0]
    require(math.isfinite(result), "Bounds exceed finite float32")
    return result


def packed_bounds(source, vertices):
    data, decl = vertices["data"], vertices["declaration"]
    origin, scale = struct.unpack_from("<3f",data,0x60), struct.unpack_from("<3f",data,0x70)
    at, = struct.unpack_from("<I",decl)
    points = list(source)
    maximum_error = 0.
    for i in range(len(source)):
        q, = struct.unpack_from("<Q",data,at+8*i)
        fields = ((q >> 8)&0xffffff, ((q >> 32)&0xffff)*256+(q&255), q >> 48)
        # Cover CPU float32, fused/higher-precision reconstruction and source.
        for point in (tuple(f32(f32(a*b)+c) for a,b,c in zip(fields,scale,origin)),
                      tuple(a*b+c for a,b,c in zip(fields,scale,origin))):
            points.append(point)
            maximum_error = max(maximum_error, math.dist(source[i],point))
    lo, hi = box(points)
    bounds = tuple(outward_float(x,-1) for x in lo), tuple(outward_float(x,1) for x in hi)
    magnitude = max(1.,*(abs(x) for x in origin),*(abs(s*m) for s,m in zip(scale,(0xffffff,0xffffff,0xffff))))
    return bounds, maximum_error + 8*magnitude*2**-23


def build_resource(resource, template, parts, rig=None, vertex_layout="float", *, part_encoder=None):
    """Append complete new geometry, preserve original skeleton/identity/shader."""
    base = bytes(resource.virtual)
    vd = template["vertex_data"]
    vertex_header = bytes(resource.physical[vd:vd+128])
    pointers, summaries, boxes = [], [], []
    require((resource.u16(template["vb"]+0x0c)&0xfff) == 4
            and (resource.u16(template["meshletbuffer"]+0x0c)&0xfff) == 4,
            "Unsupported native buffer unit size")
    palette = None
    if vertex_layout == "donor-packed":
        from native_skin_palette import build_palette
        require(rig is not None, "Packed layout requires the native skeleton")
        require(template["inline_vertex_header"],"Packed layout requires the observed inline vertex header")
        require(template["vertex_bytes"] > 128 and (part_encoder or (template["vertex_bytes"]-128)%24 == 0),
                "Invalid packed donor vertex extent")
        palette = build_palette(rig, [j for p in parts for j in p["joints"]],
                                [w for p in parts for w in p["weights"]])
    else:
        require(vertex_layout == "float", "Unknown native vertex layout")
        require(resource.virtual[template["model"]+0x31] & 0x34 == 0,
                "Direct float layout requires a direct-index template")
    palette_cursor = 0
    bone_count = len(palette["hashes"]) if palette is not None else (
        rig["bone_count"] if rig is not None else resource.u16(template["skeleton"]+0x6c))

    def clone(offset, size):
        require(offset + size <= len(base), "Template object truncated")
        return bytearray(base[offset:offset+size])

    def pointer(data, offset, value):
        struct.pack_into("<Q", data, offset, value)

    def descriptor(buffer):
        at = resource.readv(buffer + 0x28, 32, 16)
        return resource.append_virtual(clone(at, 32))

    for part in parts:
        if palette is not None:
            from native_donor_vertices import encode_donor_vertices
            native_joints = palette["joint_rows"][palette_cursor:palette_cursor+len(part["positions"])]
            palette_cursor += len(native_joints)
            if part_encoder:
                vertices = part_encoder(part, native_joints, resource, template)
            else:
                vertices = encode_donor_vertices(part["positions"],part["normals"],part["uvs"],
                    native_joints,part["weights"],vertex_header,
                    bytes(base[template["decl"]:template["decl"]+0x13c]),
                    (template["vertex_bytes"]-128)//24)
        else:
            vertices = encode_vertices(part["positions"], part["normals"], part["uvs"],
                                       part["joints"], part["weights"], vertex_header)
        flags = struct.unpack_from("<H",resource.physical,template["meshlet_data"]+2)[0] if palette is not None else 0
        bounds, margin = packed_bounds(part["positions"],vertices) if palette is not None else (box(part["positions"]),0)
        meshlets = encode_meshlets(part["positions"], part["triangles"], reserved_flags=flags,
                                   sphere_mode=palette is not None,sphere_margin=margin)
        vertex_data = vertices["data"]
        meshlet_data = meshlets["data"] + bytes(-len(meshlets["data"]) % 4)
        vp, mp = resource.append_physical(vertex_data), resource.append_physical(meshlet_data)
        declaration = resource.append_virtual(vertices["declaration"])
        vb = clone(template["vb"], 0x50)
        struct.pack_into("<I", vb, 8, len(vertex_data)//4)
        pointer(vb, 0x18, vp)
        pointer(vb, 0x28, descriptor(template["vb"]))
        pointer(vb, 0x40, declaration)
        vb_pointer = resource.append_virtual(vb)
        ml = clone(template["meshletbuffer"], 0x40)
        struct.pack_into("<I", ml, 8, len(meshlet_data)//4)
        pointer(ml, 0x18, mp)
        pointer(ml, 0x28, descriptor(template["meshletbuffer"]))
        ml_pointer = resource.append_virtual(ml)
        wrapper = clone(template["meshletwrapper"], 16)
        pointer(wrapper, 0, ml_pointer)
        if palette is not None:
            struct.pack_into("<HH",wrapper,8,meshlets["meshlet_count"],meshlets["triangle_count"])
            old, = struct.unpack_from("<I",wrapper,12)
            struct.pack_into("<I",wrapper,12,(old&0x800000ff)|(meshlets["reference_count"]<<8))
        wrapper_pointer = resource.append_virtual(wrapper)
        geometry = clone(template["geometry"], 0x50)
        struct.pack_into("<H",geometry,0x2c,bone_count)
        pointer(geometry, 8, vb_pointer)
        pointer(geometry, 0x40, wrapper_pointer)
        if template["inline_vertex_header"]:
            geometry.extend(vb[:0x48])
        pointers.append(resource.append_virtual(geometry))
        boxes.append(bounds)
        summaries.append({"source_mesh": part["name"], "source_primitive": part["primitive"],
                          "source_material": part["material"], "native_shader": 0,
                          "vertices": len(part["positions"]), "triangles": len(part["triangles"]),
                          "meshlets": meshlets["meshlet_count"], "vertex_bytes": len(vertex_data),
                          "meshlet_bytes": len(meshlet_data),"meshlet_spheres_written":palette is not None,
                          "inline_vertex_header_written":template["inline_vertex_header"]})
    ga = resource.append_virtual(struct.pack("<" + "Q"*len(pointers), *pointers))
    shader_map = resource.append_virtual(bytes(2*len(pointers)))
    union = (tuple(min(b[0][i] for b in boxes) for i in range(3)),
             tuple(max(b[1][i] for b in boxes) for i in range(3)))
    bounds = resource.append_virtual(b"".join(box_bytes(b) for b in ([union] + boxes if len(boxes) > 1 else boxes)))
    model = template["model"]
    if palette is not None:
        hashes = palette["hashes"]
        palette_pointer = resource.append_virtual(struct.pack("<"+"I"*len(hashes),*hashes))
        flags = (resource.u32(model+0x30)|0x400)&~0x1ff | min(bone_count,511)
        for offset, data in ((model+0x14,struct.pack("<H",len(hashes))),
                             (model+0x28,struct.pack("<Q",palette_pointer)),
                             (model+0x30,struct.pack("<I",flags))):
            resource.allow_patch(offset,len(data))
            resource.patch_virtual(offset,data)
    for offset, data in ((model+8, struct.pack("<QHH", ga, len(pointers), len(pointers))),
                         (model+0x18, struct.pack("<QQ", bounds, shader_map)),
                         (model+0x36, struct.pack("<H", len(pointers)))):
        resource.allow_patch(offset, len(data))
        resource.patch_virtual(offset, data)
    drawable = template["drawable"]
    lo, hi = union
    center = tuple(f32((a+b)/2) for a, b in zip(lo, hi))
    radius = outward_float(math.sqrt(sum(max(abs(c-a),abs(c-b))**2 for c,a,b in zip(center,lo,hi))),1)
    for offset, values in ((drawable+0x20, (*center, radius)),
                           (drawable+0x30, (*lo,)), (drawable+0x40, (*hi,))):
        data = struct.pack("<" + "f"*len(values), *values)
        resource.allow_patch(offset, len(data))
        resource.patch_virtual(offset, data)
    return summaries


def compare_readback(parts, actual, vertex_layout="float"):
    require(len(parts) == len(actual["geometries"]), "Readback geometry count differs")
    position_error = normal_error = uv_error = weight_error = 0.
    for expected, read in zip(parts, actual["geometries"]):
        require(read["triangles"] == expected["triangles"], "Readback topology differs")
        for key in ("positions", "normals", "uvs", "joints", "weights"):
            require(len(read[key]) == len(expected[key]), "Readback stream count differs")
        for p, n, uv, js, ws, rp, rn, ru, rj, rw in zip(
                expected["positions"], expected["normals"], expected["uvs"], expected["joints"], expected["weights"],
                read["positions"], read["normals"], read["uvs"], read["joints"], read["weights"]):
            position_error = max(position_error, *(abs(a-b) for a, b in zip(p, rp)))
            uv_error = max(uv_error, *(abs(a-b) for a, b in zip(uv, ru)))
            length = math.sqrt(sum(a*a for a in n))
            normal_error = max(normal_error, *(abs(a/length-b) for a, b in zip(n, rn)))
            total = sum(ws)
            weight_error = max(weight_error, *(abs(a/total-b/255) for a, b in zip(ws, rw)))
            require(all(a == b for a, b, w in zip(js, rj, rw) if w), "Native joint indices changed")
    require((position_error < (1e-4 if vertex_layout == "donor-packed" else 1e-5))
            and (normal_error < (.004 if vertex_layout == "donor-packed" else 1e-5))
            and (uv_error < (1/8192 if vertex_layout == "donor-packed" else 1e-5))
            and weight_error <= 1/255+1e-7,
            "Geometry/weight round trip exceeds tolerance")
    return {"position_error_m": position_error, "normal_component_error": normal_error,
            "uv_component_error": uv_error, "weight_error": weight_error}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--glb", type=Path, required=True)
    parser.add_argument("--decoded-template", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--vertex-layout", choices=("float","donor-packed"),default="donor-packed")
    args = parser.parse_args()
    require(not args.output.exists(), "Choose a new study output directory")
    rig = load_rig(args.decoded_template)
    resource = Resource.read(args.decoded_template)
    with args.decoded_template.open("rb") as stream:
        template_hash = hashlib.file_digest(stream, "sha256").hexdigest()
    template = inspect_template(resource)
    parts, materials, glb_hash = load_parts(args.glb, rig)
    summaries = build_resource(resource, template, parts, rig, args.vertex_layout)
    data = resource.serialize()
    # The separate decoder follows root pointers and bounds every stream. It
    # never calls this encoder or shares the meshlet/vertex packing functions.
    from native_readback import readback
    actual = readback(Resource(data[:16], resource.virtual, resource.physical), rig["bone_count"])
    errors = compare_readback(parts, actual, args.vertex_layout)
    args.output.mkdir(parents=True)
    destination = args.output / "OFFLINE-ONLY-Mark85.zft"
    destination.write_bytes(data)
    decoded_rig = load_rig(destination)
    require(decoded_rig["bones"] == rig["bones"], "Native skeleton changed during write")
    report = {"game_ready": False, "installable": False, "native_geometry_written": True,
              "template_sha256": template_hash, "source_glb_sha256": glb_hash,
              "output_sha256": hashlib.sha256(data).hexdigest(), "output_bytes": len(data),
              "vertex_layout": args.vertex_layout,
              "native_header_links_relocated": args.vertex_layout == "donor-packed",
              "model_local_bone_palette_written": args.vertex_layout == "donor-packed",
              "checked_meshlet_spheres": sum(g["checked_meshlet_spheres"] for g in actual["geometries"]),
              "native_bones": rig["bone_count"], "geometries": summaries,
              "triangles": sum(p["triangles"] for p in summaries),
              "vertices": sum(p["vertices"] for p in summaries), "roundtrip": errors,
              "source_materials": materials,
              "unverified": ["Runtime resource page allocation/metadata",
                             "Remaining vertex-header and buffer descriptor semantics",
                             "Meshlet triangle high bits, cone fields and runtime culling behavior",
                             "Native skinning declaration/shader compatibility",
                             "Native materials/textures: untextured template shader retained",
                             "New model identity, addon registration, LODs and collision",
                             "Flight/pose/effects integration and actual in-game validation"]}
    (args.output / "native-import-report.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    (args.output / "DO_NOT_INSTALL.txt").write_text(
        "OFFLINE GEOMETRY CONVERSION STUDY ONLY\n\nThis is not an installable Iron Man mod. "
        "Do not copy it into the game or replace its original models. The native geometry "
        "round trip does not establish runtime allocation, culling, materials or skinning. "
        "Original template identity is deliberately retained. See native-import-report.json.\n", encoding="utf-8")
    require(hashlib.sha256(args.decoded_template.read_bytes()).hexdigest() == template_hash,
            "Read-only template changed")
    print("REZ_NATIVE_GEOMETRY_STUDY_OK", json.dumps({k: report[k] for k in (
        "game_ready", "native_geometry_written", "native_bones", "triangles", "vertices", "output_bytes", "roundtrip")}))


if __name__ == "__main__":
    main()
