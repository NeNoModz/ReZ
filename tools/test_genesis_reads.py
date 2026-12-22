import random
import unittest

from genesis_reads import vectorize


def pattern(n):
    buf = 'heap_ByteAddressBuffer(_2)'
    terms = [buf + '.Load<uint>(_1 * 4 + 0)']
    terms.extend(f'{buf}.Load<uint>((_1 + {i}u) * 4 + 0)' for i in range(1, n))
    return 'uint _1 = min(_3, 2147483584u) >> 2u;\n' + f'uint{n}(' + ', '.join(terms) + ')'


class Reads(unittest.TestCase):
    def test_addresses(self):
        rng = random.Random(4287)
        for width in (2, 3, 4):
            result, counts = vectorize(pattern(width))
            self.assertEqual(counts, {width: 1})
            self.assertTrue(result.endswith(f'heap_ByteAddressBuffer(_2).Load{width}(_1 * 4)'))
            for raw in [0, 1, 3, 4, 2147483583, 2147483584, 2147483585, 4294967295] + [
                    rng.getrandbits(32) for _ in range(65536)]:
                word = min(raw, 2147483584) >> 2
                scalar = [((word + i) * 4) & 0xffffffff for i in range(width)]
                vector = list(range(word * 4, word * 4 + width * 4, 4))
                self.assertEqual(scalar, vector)

    def test_skip_unsafe(self):
        src = pattern(3)
        for s in [src.replace('2147483584u', '4294967295u'),
                  src.replace('(_2)', '(_4)', 1), src.replace('+ 1u', '+ 2u'),
                  src.replace('(_1 + 2u)', '(_5 + 2u)'), src + '\nuint _1 = 4u;']:
            self.assertEqual(vectorize(s), (s, {}))
