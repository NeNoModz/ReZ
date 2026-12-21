import struct
import unittest
import numpy as np
from o6_dictionary import frames, open_part


class Dictionary(unittest.TestCase):
    def test_wrong_kind(self):
        with self.assertRaises(ValueError):
            open_part(struct.pack('<4sIII', b'RSC8', 98, 64, 64) + bytes(128))

    def test_truncated_dictionary(self):
        with self.assertRaises(ValueError):
            open_part(struct.pack('<4sIII', b'RSC8', 177, 128, 128) + bytes(128))

    def test_vertex_frames(self):
        for u, sign in [(1, 0), (-1, 1), (0, 0)]:
            part = dict(positions=[(0,0,0),(1,0,0),(0,1,0)],
                        normals=[(0,0,1)]*3, uvs=[(0,0),(u,0),(0,1)], triangles=[(0,1,2)])
            normals, tangents = frames(part)
            n = np.frombuffer(normals,dtype='<u4')
            t = np.frombuffer(tangents,dtype='<u4')
            self.assertTrue(np.all((n & 65535) == 0x8080))
            self.assertTrue(np.all((n >> 30) == sign))
            self.assertTrue(np.all((t >> 30) == 3*(1-sign)))
