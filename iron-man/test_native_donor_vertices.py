import math
import struct
import unittest

from native_donor_vertices import encode_donor_vertices


class PackedBodyTests(unittest.TestCase):
    def setUp(self):
        h = bytearray(range(128))
        struct.pack_into('<I', h, 108, 2)
        d = bytearray(312)
        for slot, size, fmt, offset, link, tag in (
                (0, 8, 16, 128, 0, 0x142), (4, 4, 24, 328, 8, 39),
                (16, 4, 28, 428, 24, 38), (20, 4, 30, 528, 32, 37),
                (28, 4, 38, 628, 12, 40)):
            struct.pack_into('<I', h, link, offset*128+tag)
            struct.pack_into('<I', d, slot*4, offset)
            d[208+slot], d[260+slot] = size, fmt
        self.args = dict(header=bytes(h), declaration=bytes(d), source_vertex_count=25,
                         positions=[(-3, 0, -1), (1, 2, 5), (-.123, .359, .19)],
                         normals=[(1, -2, 3)]*3, uvs=[(-4, 32767/8192), (.123, -.234), (0, 0)],
                         joints=[(255, 2, 3, 4)]*3, weights=[(1, 2, 0, 0)]*3)

    def test_links(self):
        r = encode_donor_vertices(**self.args)
        self.assertTrue(r['header_linkage_checked'])
        self.assertFalse(r['game_ready'])
        self.assertFalse(r['normal_high_bits_verified'])
        self.assertEqual(len(r['data']), 200)
        self.assertEqual(r['count_units'], 50)
        h, d = bytearray(self.args['header']), bytearray(self.args['declaration'])
        for slot, link, offset in [(0, 0, 128), (4, 8, 152), (16, 24, 164),
                                   (20, 32, 176), (28, 12, 188)]:
            h[link+1] = (h[link+1] & 1) | (offset >> 1)
            h[link+2:link+4] = bytes(2)
            struct.pack_into('<I', d, slot*4, offset)
        for at in (96, 112):
            h[at:at+12] = r['data'][at:at+12]
        self.assertEqual(r['data'][:128], h)
        self.assertEqual(r['declaration'], d)

    def test_independent_decode(self):
        b = encode_donor_vertices(**self.args)['data']
        for i, pos in enumerate(self.args['positions']):
            p = b[128+i*8:136+i*8]
            fields = (p[1:4], p[:1]+p[4:6], p[6:])
            for k, field in enumerate(fields):
                origin = struct.unpack_from('<f', b, 96+4*k)[0]
                step = struct.unpack_from('<f', b, 112+4*k)[0]
                value = origin + int.from_bytes(field, 'little')*step
                self.assertAlmostEqual(value, pos[k], delta=step*.51)
            word = struct.unpack_from('<I', b, 152+4*i)[0]
            self.assertEqual(word >> 30, 0)
            normal = [((word >> k) & 1023)*2/1023-1 for k in (0, 10, 20)]
            dot = sum(a*b for a, b in zip(normal, self.args['normals'][i]))
            self.assertGreater(dot/math.hypot(*normal)/math.sqrt(14), math.cos(.002))
            self.assertEqual(b[164+i*4:168+i*4], bytes([85, 170, 0, 0]))
            self.assertEqual(b[176+i*4:180+i*4], bytes([255, 2, 0, 0]))
            for v, q in zip(self.args['uvs'][i], struct.unpack_from('<hh', b, 188+i*4)):
                self.assertAlmostEqual(v, q/8192, delta=.5/8192)

    def test_reject(self):
        cases = [dict(source_vertex_count=24), dict(header=bytes(127)),
                 dict(declaration=bytes(311)), dict(joints=[(1, 2, 256, 4)]*3),
                 dict(uvs=[(4, 0)]*3), dict(uvs=[(-4.001, 0)]*3)]
        for key, offsets in [('header', [1, 9, 13, 25, 33, 108]),
                             ('declaration', [16, 209, 208, 264, 276, 280, 288])]:
            for at in offsets:
                bad = bytearray(self.args[key])
                bad[at] ^= 2
                cases.append({key: bytes(bad)})
        for changes in cases:
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                encode_donor_vertices(**{**self.args, **changes})
