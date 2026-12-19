import unittest

from genesis_empty_mask import simplify


class EmptyMaskTests(unittest.TestCase):
    def test_exact_zero_only(self):
        pair = '(countbits(_21) + countbits(_22))'
        self.assertEqual(simplify(pair + ' != 0u)'), ('(_21 | _22) != 0u)', 1))
        for suffix in [' != 1u', ' != 0u + 1u)', ' > 1u', ' + 3u']:
            self.assertEqual(simplify(pair + suffix), (pair + suffix, 0))

    def test_population_boundaries(self):
        # Every pair of population counts plus isolated bits in either word.
        words = [(1 << n) - 1 for n in range(33)] + [1 << n for n in range(32)]
        for lo in words:
            for hi in words:
                self.assertEqual(lo.bit_count() + hi.bit_count() != 0, (lo | hi) != 0)
