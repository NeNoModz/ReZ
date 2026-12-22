import math
import struct
import unittest
from native_mesh import encode_meshlets, NO_CULL_VALUES


def decode(data):
    count, unknown, ntri, nref = struct.unpack_from('<HHII', data)
    assert unknown == 0
    triangles_at = 12 + count * 16
    refs_at = triangles_at + ntri * 4
    starts = []
    previous = (0, 0)
    for k in range(count):
        vertex, tri = struct.unpack_from('<HH', data, 12 + 16*k + 4)
        while vertex < previous[0]:
            vertex += 65536
        while tri < previous[1]:
            tri += 65536
        starts.append((vertex, tri))
        previous = (vertex, tri)
    out = []
    for k, (vertex, tri) in enumerate(starts):
        endvertex, endtri = starts[k+1] if k+1 < count else (nref, ntri)
        assert endvertex-vertex <= 128 and endtri-tri <= 128
        word = struct.unpack_from('<H', data, 12+16*k)[0]
        assert (word & 127)+1 == endvertex-vertex
        assert (word >> 7)+1 == endtri-tri
        assert data[12+16*k+8:12+16*k+16] == NO_CULL_VALUES
        for index in range(tri, endtri):
            packed = struct.unpack_from('<I', data, triangles_at+index*4)[0]
            out.append(tuple(struct.unpack_from('<H', data, refs_at+2*(vertex+((packed >> shift)&127)))[0]
                             for shift in (0, 7, 14)))
    assert len(data) == refs_at + nref*2
    return out


class MeshTests(unittest.TestCase):
    def test_order_limits_and_determinism(self):
        positions = [(i, 0, 0) for i in range(513)]
        triangles = [(i, i+1, i+2) for i in range(511)] + [(3, 3, 3)]*129
        result = encode_meshlets(positions, triangles)
        self.assertEqual(decode(result['data']), triangles)
        self.assertEqual(result, encode_meshlets(positions, triangles))
        self.assertFalse(result['culling_valid'])
        self.assertFalse(result['game_ready'])

    def test_wrap_both_starts(self):
        positions = [(i, 0, 0) for i in range(256)]
        triangles = [(i % 254, i % 254+1, i % 254+2) for i in range(140000)]
        result = encode_meshlets(positions, triangles)
        self.assertGreater(result['reference_count'], 65536)
        self.assertEqual(decode(result['data']), triangles)

    def test_triangle_limit(self):
        result = encode_meshlets([(0, 0, 0)], [(0, 0, 0)]*257)
        self.assertEqual([m['triangle_count'] for m in result['meshlets']], [128,128,1])
        self.assertEqual(len(decode(result['data'])),257)

    def check_spheres(self, positions, triangles, margin=0):
        result = encode_meshlets(positions, triangles, sphere_mode=True, sphere_margin=margin)
        data = result['data']
        self.assertTrue(result['culling_spheres_written'])
        self.assertFalse(result['culling_valid'])
        count, flags, ntri, nref = struct.unpack_from('<HHII', data)
        self.assertEqual(ntri, len(triangles))
        refs_at = 12 + 16 * count + 4 * ntri
        end = refs_at + nref * 2
        self.assertEqual(data[end:], bytes(-end % 16))
        cursor = total = 0
        for i in range(count):
            word, radius, lo, tri, xy, z = struct.unpack_from('<HeHHII', data, 12 + 16*i)
            self.assertEqual(lo + ((word & 0x4000) << 2), cursor)
            self.assertEqual(tri, total)
            self.assertEqual((word >> 15, xy >> 24, z >> 12), (0, 0, 0))
            center = tuple((v - 2047.5)/16 for v in (xy & 4095, xy >> 12, z))
            self.assertEqual(result['meshlets'][i]['sphere_center'], center)
            self.assertEqual(result['meshlets'][i]['sphere_radius'], radius)
            reach = 0.001
            for _ in range((word & 127) + 1):
                index, = struct.unpack_from('<H', data, refs_at + 2*cursor)
                reach = max(reach, math.dist(center, positions[index]) + margin)
                cursor += 1
            self.assertGreaterEqual(radius, reach)
            bits, = struct.unpack_from('<H', data, 14 + 16*i)
            self.assertLess(struct.unpack('<e', struct.pack('<H', bits-1))[0], reach)
            total += ((word >> 7) & 127) + 1
        self.assertEqual((cursor, total), (nref, ntri))
        return result

    def test_sphere_grid_margin_and_rounding(self):
        result = self.check_spheres([(200,-140,0)], [(0,0,0)], 0.012)
        self.assertEqual(result['meshlets'][0]['sphere_center'], (127.96875,-127.96875,0.03125))
        self.check_spheres([(0.03125,)*3], [(0,0,0)])
        self.check_spheres([(0.03125,)*3], [(0,0,0)], 1.00001)

    def test_sphere_limits(self):
        positions = [(i/100, -i/500, i/32) for i in range(252)]
        tris = [(i,i+1,i+2) for i in range(0,252,3)]
        result = self.check_spheres(positions, tris*270)
        self.assertGreater(result['meshlets'][-1]['first_reference'], 65535)
        with self.assertRaisesRegex(ValueError, '17 bits'):
            encode_meshlets(positions, tris*521, sphere_mode=True)
        self.check_spheres(positions, [(0,1,2)]*65535)
        with self.assertRaisesRegex(ValueError, 'triangle count'):
            encode_meshlets(positions, [(0,1,2)]*65536, sphere_mode=True)
        for x, margin in [(1e308,0), (math.inf,0), (0,math.nan), (0,-1), (0,65504)]:
            with self.assertRaises(ValueError):
                encode_meshlets([(x,0,0)], [(0,0,0)], sphere_mode=True, sphere_margin=margin)

    def test_invalid(self):
        for positions, triangles in [([], []), ([(0,0,0)], []),
                ([(0,0,0)], [(0,0,1)]), ([(0,0,0)], [(-1,0,0)]),
                ([(0,0,0)], [(False,0,0)]), ([(0,0,0)], [(0,0)]),
                ([(float('nan'),0,0)], [(0,0,0)]),
                ([(0,0,0)]*65536, [(0,0,0)])]:
            with self.subTest(positions=len(positions), triangles=triangles[:1]):
                with self.assertRaises(ValueError):
                    encode_meshlets(positions, triangles)


if __name__ == '__main__':
    unittest.main()
