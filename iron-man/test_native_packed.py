"""Synthetic packed donor and palette integration. No game resources required."""
from pathlib import Path
import struct
import sys
import unittest

from native_import import build_resource
from native_readback import readback
from native_resource import Resource, inspect_template
from test_native_import import reader_fixture


def packed_donor():
    resource = reader_fixture()
    info = inspect_template(resource)
    # Three donor vertices. Explicit offsets keep this fixture independent of
    # the packed writer's offset calculations. Tags occupy the low byte.
    data = bytearray(200)
    struct.pack_into("<I3f", data, 108, 2, 1, 1, 1)
    decl = bytearray(316)
    struct.pack_into("<I",decl,0x138,3<<10|0x61)
    for slot, offset, size, fmt, field, tag in (
        (0, 128, 8, 16, 0, 0x10), (4, 152, 4, 24, 8, 0x18),
        (16, 164, 4, 28, 24, 0x1c), (20, 176, 4, 30, 32, 0x1e),
        (28, 188, 4, 38, 12, 0x26),
    ):
        struct.pack_into("<I", decl, slot*4, offset)
        decl[208+slot], decl[260+slot] = size, fmt
        struct.pack_into("<I", data, field, offset*128 + tag)
    struct.pack_into("<3Q", data, 128, 0, 256, 1)
    struct.pack_into("<3I", data, 152, *([0x3ff80200]*3))
    data[164:176] = bytes((255, 0, 0, 0))*3
    vb = info["vb"]
    resource.patch_virtual(vb+8, struct.pack("<I", 50))
    resource.patch_virtual(vb+24, struct.pack("<Q", resource.append_physical(data)))
    resource.patch_virtual(vb+64, struct.pack("<Q", resource.append_virtual(decl)))
    resource.patch_virtual(info["geometry"]+0x50,bytes(resource.virtual[vb:vb+0x48]))
    struct.pack_into("<H", resource.physical, info["meshlet_data"]+2, 0x8000)
    # Establish a fresh immutable baseline, including the manually staged donor.
    return Resource(resource.serialize()[:16], resource.virtual, resource.physical)


def packed_fixture(resource=None):
    if resource is None:
        resource = packed_donor()
    rig = dict(bone_count=300, bones=[dict(index=i, name_hash=i) for i in range(300)])
    part = dict(name="synthetic", primitive=0, material=None,
                positions=[(0,0,0), (1,0,0), (0,1,0), (1,1,1)],
                normals=[(0,0,1)]*4, uvs=[(0,0), (1,0), (0,1), (1,1)],
                joints=[(299,0,0,0), (7,0,0,0), (299,7,0,0), (7,299,0,0)],
                weights=[(1,0,0,0), (1,0,0,0), (.75,.25,0,0), (.5,.5,0,0)],
                triangles=[(0,1,2), (2,1,3)])
    build_resource(resource, inspect_template(resource), [part], rig, "donor-packed")
    return resource


class PackedIntegration(unittest.TestCase):
    def test_palette_and_bytes(self):
        resource = packed_donor()
        donor = inspect_template(resource)
        physical = bytes(resource.physical)
        bones = resource.readv(donor["skeleton"]+40, 300*80)
        before = bytes(resource.virtual[bones:bones+300*80])
        packed_fixture(resource)
        payload = resource.serialize()
        resource = Resource(payload[:16], resource.virtual, resource.physical)
        self.assertEqual(resource.virtual[bones:bones+300*80], before)
        self.assertEqual(resource.physical[:len(physical)], physical)
        info = inspect_template(resource)
        model = info["model"]
        self.assertEqual(resource.virtual[model+49], 4)
        self.assertEqual(resource.u32(model+48)&511,2)
        self.assertEqual(resource.u16(model+20), 2)
        self.assertEqual(resource.u32(info["decl"]+0x138),4<<10|0x61)
        self.assertEqual(resource.u16(info["geometry"]+0x2c),2)
        self.assertTrue(info["inline_vertex_header"])
        palette = resource.readv(model+40, 8)
        self.assertEqual(struct.unpack_from("<II", resource.virtual, palette), (7,299))
        self.assertEqual(struct.unpack_from("<H", resource.physical, info["meshlet_data"]+2)[0], 0x8000)
        vd = info["vertex_data"]
        self.assertEqual(resource.physical[vd+192:vd+196], bytes((1,0,0,0)))
        for slot, field, offset in ((0,0,128), (4,8,160), (16,24,176), (20,32,192), (28,12,208)):
            word, = struct.unpack_from("<I", resource.physical, vd+field)
            old, = struct.unpack_from("<I", physical, donor["vertex_data"]+field)
            self.assertEqual(word & 255, old & 255)
            self.assertEqual((word >> 8)*2, offset)
            self.assertEqual(resource.u32(info["decl"]+4*slot), offset)
        actual = readback(resource, bone_count=300)
        self.assertEqual((actual["vertex_count"], actual["triangle_count"]), (4,2))
        geo, = actual["geometries"]
        self.assertEqual(geo["joints"], [(299,0,0,0), (7,0,0,0), (299,7,0,0), (7,299,0,0)])
        self.assertEqual(geo["weights"][2], (191,64,0,0))
        self.assertEqual(geo["triangles"], [(0,1,2), (2,1,3)])
        self.assertEqual(geo["uvs"][3], (1,1))
        self.assertEqual(geo["checked_meshlet_spheres"],geo["meshlet_count"])

    def test_runtime_metadata_corruption(self):
        fields = [("decl",0x138),("geometry",0x2c),("meshletwrapper",8),
                  ("meshletwrapper",10),("meshletwrapper",12),("geometry",0x58)]
        for key,offset in fields:
            resource = packed_fixture()
            info = inspect_template(resource)
            struct.pack_into("<H",resource.virtual,info[key]+offset,0)
            with self.subTest(key=key,offset=offset), self.assertRaises(ValueError):
                readback(resource,300)

    def test_culling_sphere_corruption(self):
        for offset,fmt,value in ((14,"H",0),(20,"I",0),(12,"H",0x4000)):
            resource = packed_fixture()
            start = inspect_template(resource)["meshlet_data"]
            struct.pack_into("<"+fmt,resource.physical,start+offset,value)
            with self.subTest(offset=offset), self.assertRaises(ValueError):
                readback(resource,300)

    def test_stale_link(self):
        resource = packed_donor()
        at = inspect_template(resource)["vertex_data"] + 8
        old = resource.physical[at:at+4]
        packed_fixture(resource)
        at = inspect_template(resource)["vertex_data"] + 8
        resource.physical[at:at+4] = old
        with self.assertRaisesRegex(ValueError, "header stream offset"):
            readback(resource, 300)

    def test_bad_palette(self):
        for hashes in ((7,300), (7,7), (299,7)):
            with self.subTest(hashes=hashes):
                resource = packed_fixture()
                at = resource.readv(inspect_template(resource)["model"]+40, 8)
                struct.pack_into("<II", resource.virtual, at, *hashes)
                with self.assertRaisesRegex(ValueError, "bone hash|hash order"):
                    readback(resource, 300)

    def test_strict_packed_bounds(self):
        resource = packed_donor()
        rig = dict(bone_count=300,bones=[dict(index=i,name_hash=i) for i in range(300)])
        part = dict(name="cancellation",primitive=0,material=None,
                    positions=[(0,0,-1),(1,0,.001),(0,1,-.5)],
                    normals=[(0,0,1)]*3,uvs=[(0,0)]*3,
                    joints=[(299,0,0,0)]*3,weights=[(1,0,0,0)]*3,triangles=[(0,1,2)])
        build_resource(resource,inspect_template(resource),[part],rig,"donor-packed")
        actual = readback(resource,300)
        info = inspect_template(resource)
        lo = struct.unpack_from("<3f",resource.virtual,info["bounds"])
        hi = struct.unpack_from("<3f",resource.virtual,info["bounds"]+16)
        for point in actual["geometries"][0]["positions"]:
            self.assertTrue(all(a <= x <= b for a,x,b in zip(lo,point,hi)))
        # The source endpoint is slightly smaller than its float32 dequantized
        # value; an approximate-equality-only checker would miss this.
        struct.pack_into("<f",resource.virtual,info["bounds"]+24,.001)
        with self.assertRaisesRegex(ValueError,"strictly enclose"):
            readback(resource,300)

    def test_layout_input_gates(self):
        resource = packed_fixture()
        part = dict(name="gated",primitive=0,material=None,positions=[(0,0,0)]*3,
                    normals=[(0,0,1)]*3,uvs=[(0,0)]*3,joints=[(0,0,0,0)]*3,
                    weights=[(1,0,0,0)]*3,triangles=[(0,1,2)])
        with self.assertRaisesRegex(ValueError,"direct-index template"):
            build_resource(resource,inspect_template(resource),[part])
        resource = packed_donor()
        info = inspect_template(resource)
        struct.pack_into("<H",resource.virtual,info["vb"]+12,8)
        with self.assertRaisesRegex(ValueError,"buffer unit size"):
            build_resource(resource,info,[part])


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--write-reader-fixture":
        resource = packed_fixture()
        readback(resource, 300)
        Path(sys.argv[2]).write_bytes(resource.serialize())
    else:
        unittest.main()
