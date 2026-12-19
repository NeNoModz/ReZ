"""Hand-built triangle records, independent of the experimental encoders."""
import struct
import unittest

from native_readback import readback
from native_resource import Resource
from test_native_resource import fixture


def triangle():
    v = fixture().virtual
    struct.pack_into("<I",v,0x638,3<<10)
    struct.pack_into("<8f", v, 0x380, 0,0,0,0, 1,2,0,1)
    struct.pack_into("<4f", v, 0x120, .5,1,0, 1.118034)
    struct.pack_into("<3f", v, 0x140, 1,2,0)
    struct.pack_into("<H", v, 0x2ec, 2)
    p = bytearray(320)
    # 128-byte prefix, 3 positions, 3 normals, UVs, joints then weights.
    struct.pack_into("<I", v, 0x458, 65)
    struct.pack_into("<I", v, 0x648, 10)
    struct.pack_into("<Q", v, 0x658, 0x60000110)
    for slot, start, stride, fmt in ((0, 128, 12, 6), (4, 164, 12, 6), (28, 200, 8, 16),
                                     (20, 224, 8, 12), (16, 248, 4, 28)):
        struct.pack_into("<I", v, 0x500+4*slot, start)
        v[0x5d0+slot] = stride
        v[0x604+slot] = fmt
    struct.pack_into("<9f", p, 128, 0,0,0, 1,0,0, 0,2,0)
    struct.pack_into("<9f", p, 164, *(0,0,1)*3)
    struct.pack_into("<6f", p, 200, 0,0, 1,0, 0,1)
    struct.pack_into("<12H", p, 224, *(1,0,0,0)*3)
    p[248:260] = bytes((180,75,0,0))*3
    struct.pack_into("<HHII", p, 272, 1,0,1,3)
    struct.pack_into("<H", p, 284, 2)
    struct.pack_into("<I3H", p, 300, 0x8080, 0,1,2)
    return Resource(struct.pack("<4sIII", b"RSC8", 0x1f62, 0x806, 322), v, p)


class TestReadback(unittest.TestCase):
    def test_triangle(self):
        result = readback(triangle(), 2)
        self.assertEqual(result["vertex_count"], 3)
        g, = result["geometries"]
        self.assertEqual(g["triangles"], [(0,1,2)])
        self.assertEqual(g["bounds"], ((0,0,0),(1,2,0)))
        self.assertEqual(g["normals"], [(0,0,1)]*3)
        self.assertEqual(g["uvs"][2], (0,1))
        self.assertEqual(g["joints"][0], (1,0,0,0))
        self.assertEqual(g["weights"][0], (180,75,0,0))
        self.assertFalse(result["game_ready"])

    def test_invalid_vertex_streams(self):
        for offset, value in ((0x510,128), (0x540,252), (0x500,0), (0x604,7),
                              (0x5d4,4), (0x458,64), (0x658,0x60000000)):
            with self.subTest(offset=offset):
                r = triangle()
                struct.pack_into("<I", r.virtual, offset, value)
                with self.assertRaises(ValueError):
                    readback(r)
        with self.assertRaises(ValueError):
            readback(triangle(), 3)

    def test_bad_model_and_drawable_bounds(self):
        for at in (0x380, 0x394, 0x130, 0x140, 0x12c):
            resource = triangle()
            struct.pack_into("<f", resource.virtual, at, 0.25)
            with self.subTest(at=at), self.assertRaises(ValueError):
                readback(resource)

    def test_invalid_physical_data(self):
        for offset, fmt, value in ((128,"f",float("nan")), (172,"f",0), (200,"f",float("inf")),
                                   (224,"H",2), (248,"B",100), (272,"H",0),
                                   (276,"I",129), (284,"H",3), (288,"H",1),
                                   (290,"H",1), (300,"I",3), (300,"I",1<<31),
                                   (308,"H",65535), (310,"B",1)):
            with self.subTest(offset=offset):
                r = triangle()
                struct.pack_into("<"+fmt, r.physical, offset, value)
                with self.assertRaises(ValueError):
                    readback(r)

    def test_wrapped_triangle_start(self):
        r = triangle()
        count = 513
        md = bytearray(struct.pack("<HHII", count, 0, count*128, count*3))
        for i in range(count):
            md.extend(struct.pack("<4H8x", 0x3f82, 0, 3*i, (128*i) % 65536))
        md.extend(bytes.fromhex("80800000")*(count*128))
        md.extend(bytes.fromhex("000001000200")*count)
        md.extend(bytes(2))
        struct.pack_into("<I", r.virtual, 0x648, len(md)//4)
        struct.pack_into("<Q", r.virtual, 0x658, r.append_physical(md))
        self.assertEqual(readback(r)["triangle_count"], 65664)


if __name__ == "__main__":
    unittest.main()
