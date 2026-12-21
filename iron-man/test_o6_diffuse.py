import unittest
import numpy as np
from o6_diffuse import tile, untile


class Swizzle(unittest.TestCase):
    def test_single_pixel(self):
        data = bytes([17,18,19,20])
        self.assertEqual(tile(data,1,1),data+bytes(4092))

    def test_two_dimensional_blocks(self):
        pixels = np.arange(69*65,dtype='<u4').reshape(65,69)
        data = tile(pixels.tobytes(),69,65)
        words = np.frombuffer(data,'<u4')
        for at,x,y in [(4,0,1),(32,4,0),(512,16,0),(1024,32,0),(3072,0,32)]:
            self.assertEqual(words[at],pixels[y,x])
        self.assertEqual(untile(data,69,65),pixels.tobytes())

    def test_invalid_extent(self):
        with self.assertRaises(ValueError):
            tile(bytes(4),2,1)
