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
