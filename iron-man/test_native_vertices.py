import struct
import unittest
from native_vertices import encode_vertices


class VertexTests(unittest.TestCase):
    def encode(self, **changes):
        args = dict(positions=[(1,-2,3)], normals=[(0,0,2)], uvs=[(10,-30)],
                    joints=[(560,300,99,123)], weights=[(0.5,0.5,0,0)], header=bytes(range(128)))
        args.update(changes)
        return encode_vertices(**args)

    def test_independent_decode(self):
        r = self.encode()
        d, decl = r['data'], r['declaration']
        self.assertEqual(d[:128], bytes(range(128)))
        self.assertEqual(len(decl),0x13c)
        self.assertEqual(struct.unpack_from('<I', decl, 0x138)[0], 1 << 10)
        expected = [(0,12,6),(4,12,6),(16,4,0x1c),(20,8,0x0c),(28,8,0x10)]
        offsets = {}
        for slot,size,fmt in expected:
            offsets[slot] = struct.unpack_from('<I',decl,slot*4)[0]
            self.assertEqual((decl[0xd0+slot],decl[0x104+slot]),(size,fmt))
            self.assertEqual(offsets[slot]%4,0)
        self.assertEqual(struct.unpack_from('<3f',d,offsets[0]),(1,-2,3))
        self.assertEqual(struct.unpack_from('<3f',d,offsets[4]),(0,0,1))
        self.assertEqual(struct.unpack_from('<2f',d,offsets[28]),(10,-30))
        self.assertEqual(tuple(d[offsets[16]:offsets[16]+4]),(128,127,0,0))
        self.assertEqual(struct.unpack_from('<4H',d,offsets[20]),(560,300,0,0))
        self.assertEqual(r['count_units']*4,len(d))

    def test_quantization(self):
        for weights in [(1,1,1,1),(0,0,1,0),(1e308,1e308,0,0),(1e-300,1,2,3)]:
            r = self.encode(weights=[weights])
            o = r['stream_offsets'][16]
            q = r['data'][o:o+4]
            self.assertEqual(sum(q),255)
            for w,v in zip(weights,q):
                if w == 0:
                    self.assertEqual(v,0)

    def test_invalid(self):
        for changes in [dict(positions=[]),dict(header=b''),dict(normals=[(0,0,0)]),
                dict(uvs=[(float('nan'),0)]),dict(positions=[(1e300,0,0)]),
                dict(joints=[(65536,0,0,0)]),dict(joints=[(True,0,0,0)]),
                dict(weights=[(0,0,0,0)]),dict(weights=[(-1,2,0,0)]),
                dict(weights=[(1,2,3)]),dict(normals=[] )]:
            with self.subTest(changes=changes):
                with self.assertRaises(ValueError):
                    self.encode(**changes)


if __name__ == '__main__':
    unittest.main()
