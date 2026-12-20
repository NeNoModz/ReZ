import unittest
from collections import Counter
from pathlib import Path

from genesis_iii_rdna import check_delta, rewrite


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


class Wave32(unittest.TestCase):
    def test_only_the_leader_changes(self):
        for setup in ("", FLAG, FLAG + ADDRESS):
            with self.subTest(setup=setup):
                result = rewrite(HEADER + MASK + setup + READ)
                self.assertEqual(result.count("WaveReadLaneFirst("), 4)
                self.assertTrue(result.endswith(setup + "        uint _12 = WaveReadLaneFirst(_10);\n"))
                self.assertNotIn("WaveActiveBallot", result)

    def test_predicated_ballot_is_preserved(self):
        # A predicate can leave the mask empty or exclude the first active lane.
        body = MASK.replace("true", "_3 != 0u") + READ
        self.assertEqual(rewrite(HEADER + body), rewrite(HEADER) + body)

    def test_unreviewed_uses_fail_closed(self):
        for body in (MASK + "        if (_5)\n" + READ, MASK + READ.replace("_6.x", "_7.x"),
                     MASK + READ + "        uint _13 = _6.x;\n", MASK + READ.replace("_6.x", "_6.y")):
            with self.subTest(body=body), self.assertRaises(ValueError):
                rewrite(HEADER + body)
        for header in (HEADER.replace("32", "64"), "#define AMD_VARIANT\n" + HEADER):
            with self.assertRaises(ValueError):
                rewrite(header + MASK + READ)

    def test_partial_waves(self):
        # Cover each possible lowest active lane, including lane 31 alone.
        for first in range(32):
            for upper in (0, 0xaaaaaaaa, 0x55555555, 0xffffffff):
                active = (1 << first) | (upper & (-2 << first))
                self.assertEqual((active & -active).bit_length() - 1, first)

    def test_exact_per_shader_dxil_delta(self):
        for shader, extra in (("1250dc0656b3c091", 12), ("693d1d787d4a22eb", 6),
                              ("221925bf9ed4e06e", 0)):
            path = Path(shader + ".compute.hlsl")
            before = Counter(waveActiveBallot=1 + extra, firstbitlow=1 + extra,
                             **{"unaryBits.i32": 1 + extra, "waveReadLaneAt.i32": 3 + extra})
            after = Counter({"waveReadLaneFirst.i32": 3 + extra})
            new = 100 - 3 * (1 + extra)
            check_delta(path, before, after, 100, new)
            with self.assertRaises(ValueError):
                check_delta(path, before, after, 100, new - 1)
            for changed in ("branches", "rayQuery_TraceRayInline", "textureStore.i32", "barrier"):
                with self.subTest(changed=changed), self.assertRaises(ValueError):
                    check_delta(path, before, after + Counter({changed: 1}), 100, new)
