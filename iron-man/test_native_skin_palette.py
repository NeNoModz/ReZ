import unittest

from native_skin_palette import build_palette, resolve_palette


def skeleton(n=560):
    return {"bone_count": n, "bones": [{"index": i, "name_hash": 0xf0000000-i}
                                       for i in range(n)]}


class TestPalette(unittest.TestCase):
    def test_slots_and_zero_lanes(self):
        rig = skeleton()
        p = build_palette(rig, [(2, 559, 8, 257), (257, 2, 0, 0)],
                          [(0.75, 0.25, 0, 0), (128, 127, 0, 0)])
        self.assertEqual(p["native_indices"], [559, 257, 2])
        self.assertEqual(p["hashes"], [0xeffffdd1, 0xeffffeff, 0xeffffffe])
        self.assertEqual(p["joint_rows"], [(2, 0, 0, 0), (1, 2, 0, 0)])
        self.assertEqual(resolve_palette(p["hashes"], rig), [559, 257, 2])

    def test_independent_native_order(self):
        rig = skeleton(3)
        for bone, value in zip(rig["bones"], [0x80000000, 0, 23]):
            bone["name_hash"] = value
        self.assertEqual(resolve_palette([0, 23, 0x80000000], rig), [1, 2, 0])
        for bad in ([], [1], [0, 0], [23, 0], [False], [0.0]):
            with self.assertRaises(ValueError):
                resolve_palette(bad, rig)

    def test_slot_limit(self):
        rig = skeleton()
        joints = [(i, 0, 0, 0) for i in range(257)]
        weights = [(1, 0, 0, 0)] * 257
        p = build_palette(rig, joints[:-1], weights[:-1])
        self.assertEqual(p["joint_rows"][0], (255, 0, 0, 0))
        self.assertEqual(len(resolve_palette(p["hashes"], rig)), 256)
        with self.assertRaises(ValueError):
            build_palette(rig, joints, weights)
        with self.assertRaises(ValueError):
            resolve_palette(sorted(b["name_hash"] for b in rig["bones"][:257]), rig)

    def test_bad_rig(self):
        for key, value in (("name_hash", 0xf0000000), ("name_hash", 2**32), ("index", 0)):
            rig = skeleton(2)
            rig["bones"][1][key] = value
            with self.assertRaises(ValueError):
                build_palette(rig, [(0, 0, 0, 0)], [(1, 0, 0, 0)])
            with self.assertRaises(ValueError):
                resolve_palette([0xf0000000], rig)

    def test_bad_rows(self):
        rig = skeleton(2)
        joints = [(1, 0, 0, 0)]
        weights = [(1, 0, 0, 0)]
        for bad in ((1, 0), (2, 0, 0, 0), (-1, 0, 0, 0), (True, 0, 0, 0)):
            with self.assertRaises(ValueError):
                build_palette(rig, [bad], weights)
        for bad in ((1, 0), (0,)*4, (1, -1, 0, 0), (1, None, 0, 0),
                    (float("nan"), 1, 0, 0), (float("inf"), 1, 0, 0)):
            with self.assertRaises(ValueError):
                build_palette(rig, joints, [bad])
        for j, w in (([], []), (joints, []), ([], weights)):
            with self.assertRaises(ValueError):
                build_palette(rig, j, w)


if __name__ == "__main__":
    unittest.main()
