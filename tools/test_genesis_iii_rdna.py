import unittest
from collections import Counter
from pathlib import Path

from genesis_iii_rdna import SHADERS, TILED, UNTILED, check_delta, rewrite, rewrite_addresses, rewrite_leaders


HEADER = """[WaveSize(32)]
    uint4 _1 = WaveActiveBallot(true);
    uint _2 = firstbitlow(_1.x);
    uint _3 = WaveReadLaneAt(_20, _2);
    uint _4 = WaveReadLaneAt(_21, _2);
    uint _5 = WaveReadLaneAt(_22, _2);
    if (_5)
    {
"""
MASK = "        uint4 _6 = WaveActiveBallot(true);\n"
FLAG = "        uint _7 = 516u | _3;\n"
ADDRESS = """        uint _8 = _4 & 65535u;
        uint64_t _9 = (uint64_t(_3) | (uint64_t(_8) << 32ull)) >> 8ull;
        uint _10 = uint(_9);
        uint _11 = uint(_9 >> 32ull);
"""
READ = "        uint _12 = WaveReadLaneAt(_10, firstbitlow(_6.x));\n"
VOTES = """    uint4 _60 = WaveActiveBallot(_50);
    uint _61 = countbits(_60.x);
    uint4 _62 = WaveActiveBallot(_51);
    uint _63 = countbits(_62.x);
"""
INLINE = "uint((uint64_t(_3) | (uint64_t(_8) << 32ull)) >> 8ull)"


class Wave32(unittest.TestCase):
    def test_only_the_leader_changes(self):
        for setup in ("", FLAG, FLAG + ADDRESS):
            with self.subTest(setup=setup):
                result = rewrite_leaders(HEADER + MASK + setup + READ)
                self.assertEqual(result.count("WaveReadLaneFirst("), 4)
                self.assertTrue(result.endswith(setup + "        uint _12 = WaveReadLaneFirst(_10);\n"))
                self.assertNotIn("WaveActiveBallot", result)

    def test_predicated_ballot_is_preserved(self):
        # A predicate can leave the mask empty or exclude the first active lane.
        body = MASK.replace("true", "_3 != 0u") + READ
        self.assertEqual(rewrite_leaders(HEADER + body), rewrite_leaders(HEADER) + body)

    def test_unreviewed_uses_fail_closed(self):
        for body in (MASK + "        if (_5)\n" + READ, MASK + READ.replace("_6.x", "_7.x"),
                     MASK + READ + "        uint _13 = _6.x;\n", MASK + READ.replace("_6.x", "_6.y")):
            with self.subTest(body=body), self.assertRaises(ValueError):
                rewrite_leaders(HEADER + body)
        for header in (HEADER.replace("32", "64"), "#define AMD_VARIANT\n" + HEADER):
            with self.assertRaises(ValueError):
                rewrite_leaders(header + MASK + READ)

    def test_partial_waves(self):
        # Cover each possible lowest active lane, including lane 31 alone.
        for first in range(32):
            for upper in (0, 0xaaaaaaaa, 0x55555555, 0xffffffff):
                active = (1 << first) | (upper & (-2 << first))
                self.assertEqual((active & -active).bit_length() - 1, first)

    def test_count_votes_without_changing_address_or_normalization(self):
        body = "[WaveSize(32)]\n" + ADDRESS + VOTES + "    if (_61 != 0u) { float x = 1.0f / float(_61); }\n"
        expected = body.replace(VOTES, "    uint _61 = WaveActiveCountBits(_50);\n"
                                       "    uint _63 = WaveActiveCountBits(_51);\n")
        for shader in ("881646f629ed5b13", "a96bb7e19625fc8d", "b1e1f8b58b12a8bb"):
            self.assertEqual(rewrite(body, shader), expected)
        for bad in (body.replace("_60.x", "_60.y"), body + "    uint _74 = _62.x;\n",
                    body.replace("    uint _61", "    if (_50)\n    uint _61"),
                    body.replace("[WaveSize(32)]", "[WaveSize(64)]"), "#define AMD_VARIANT\n" + body):
            with self.assertRaises(ValueError):
                rewrite(bad, "881646f629ed5b13")

    def test_vote_masks(self):
        masks = [0, 0x55555555, 0xaaaaaaaa, 0xffffffff] + [1 << i for i in range(32)]
        for active in masks:
            for predicate in masks:
                votes = sum(1 for i in range(32) if active & (1 << i) and predicate & (1 << i))
                self.assertEqual((active & predicate).bit_count(), votes)

    def test_preserve_both_address_words(self):
        # The 64 basis bits cover the full mapping. Mixed patterns also check
        # that bits shifted across the 32-bit boundary land in the right word.
        for address in [0, 0xffffffffffffffff, 0x0123456789abcdef] + [1 << i for i in range(64)]:
            lo, hi = address & 0xffffffff, address >> 32
            low_word = ((lo >> 8) | (hi << 24)) & 0xffffffff
            self.assertEqual(((hi >> 8) << 32) | low_word, address >> 8)
        self.assertEqual(rewrite_addresses(INLINE, 1), "((_3 >> 8u) | (_8 << 24u))")
        self.assertEqual(rewrite_addresses(ADDRESS, 1), """        uint _8 = _4 & 65535u;
        uint2 _9 = uint2((_3 >> 8u) | (_8 << 24u), _8 >> 8u);
        uint _10 = _9.x;
        uint _11 = _9.y;
""")

    def test_reject_unexpected_word_uses(self):
        for bad in (ADDRESS.replace(" >> 32ull", ""), ADDRESS + "    uint _44 = uint(_9);\n",
                    ADDRESS.replace(" >> 8ull", " >> 9ull"), ADDRESS.replace("uint(_9)", "uint(_7)"),
                    ADDRESS.replace("uint(_9)", "asuint(_9)"), "as" + INLINE):
            with self.assertRaises(ValueError):
                rewrite_addresses(bad, 1)

    def test_groups_are_disjoint(self):
        self.assertFalse(TILED.keys() & UNTILED.keys())
        self.assertEqual(len(SHADERS), 20)
        self.assertEqual(sum(SHADERS.values()), 180)

    def test_exact_per_shader_dxil_delta(self):
        for shader, leaders, votes, addresses in (("1250dc0656b3c091", 13, 3, 24),
                                                  ("693d1d787d4a22eb", 7, 3, 12),
                                                  ("221925bf9ed4e06e", 1, 3, 6),
                                                  ("43ce3255529b200a", 0, 2, 8),
                                                  ("881646f629ed5b13", 0, 2, 0)):
            path = Path(shader + ".compute.hlsl")
            reads = leaders + 2 if leaders else 0
            before = Counter(waveActiveBallot=leaders + votes, firstbitlow=leaders, countbits=votes,
                             wide=6 * addresses, **{"unaryBits.i32": leaders + votes, "waveReadLaneAt.i32": reads})
            after = Counter(waveAllOp=votes, wave_counts=votes, **{"waveReadLaneFirst.i32": reads})
            new = 1000 - 3 * leaders - 2 * votes - 4 * addresses
            check_delta(path, before, after, 1000, new)
            with self.assertRaises(ValueError):
                check_delta(path, before, after, 1000, new - 1)
            for changed in ("branches", "rayQuery_TraceRayInline", "textureStore.i32", "barrier",
                            "wide", "wave_counts", "countbits"):
                with self.subTest(changed=changed), self.assertRaises(ValueError):
                    check_delta(path, before, after + Counter({changed: 1}), 1000, new)
