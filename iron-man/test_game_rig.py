"""Synthetic skeleton fixtures only; no game resources checked into tests."""
import json
from pathlib import Path
import struct
import tempfile
import unittest

from game_rig import load_rig, VIRTUAL_BASE

SKELETON = 0x40
BONES = 0x100
INVERSE = 0x1A0
PARENTS = 0x220
TABLE = 0x230
NAMES = (0x280, 0x2A0)
VIRTUAL_SIZE = 0x400
PHYSICAL_SIZE = 0x10
NAME_HASHES = (0x76543210, 0xDEAD1234)
TAGS = (0, 0x1234)
NATIVE_NAMES = ("SKEL_ROOT", "SKEL_Test")


def two_bone_resource():
    data = bytearray(VIRTUAL_SIZE)
    struct.pack_into("<IIQQQ", data, SKELETON + 0x18, 8, 4,
                     VIRTUAL_BASE + TABLE, VIRTUAL_BASE + BONES,
                     VIRTUAL_BASE + INVERSE)
    struct.pack_into("<Q", data, SKELETON + 0x40, VIRTUAL_BASE + PARENTS)
    struct.pack_into("<H", data, SKELETON + 0x6C, 2)
    struct.pack_into("<2h", data, PARENTS, -1, 0)
    for index, name in enumerate(NATIVE_NAMES):
        at = BONES + index * 0x50
        struct.pack_into("<4f", data, at, 0, 0, 0, 1)
        struct.pack_into("<3fI", data, at + 0x10, index, 2, 3, NAME_HASHES[index])
        struct.pack_into("<3f", data, at + 0x20, 1, 1, 1)
        struct.pack_into("<Q", data, at + 0x30, VIRTUAL_BASE + NAMES[index])
        struct.pack_into("<IhhHHHH", data, at + 0x40,
                         0x11, -1, index - 1, index, TAGS[index], index, 2)
        # Last column includes finite non-affine metadata intentionally.
        struct.pack_into("<16f", data, INVERSE + index * 64,
                         1, 0, 0, 2, 0, 1, 0, -3, 0, 0, 1, 9, 0, 0, 0, 7)
        encoded = name.encode() + b"\0"
        data[NAMES[index]:NAMES[index] + len(encoded)] = encoded
    for slot, (key, index) in enumerate([
        (TAGS[0], 0), (NAME_HASHES[0], 0), (NAME_HASHES[1], 1), (TAGS[1], 1),
        *((0xFFFFFFFF, 0) for _ in range(4)),
    ]):
        struct.pack_into("<II", data, TABLE + 8 * slot, key, index)
    # Header low size-word nibbles are flags rather than decoded sizes.
    return bytearray(struct.pack("<4sIII", b"RSC8", 0x1F62,
                                 VIRTUAL_SIZE | 0x80000006, PHYSICAL_SIZE | 2)
                     + data + bytes(PHYSICAL_SIZE))


class GameRigTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.path = Path(self.temp.name) / "synthetic.zft"
        self.glb = Path(self.temp.name) / "synthetic.glb"
        self.raw = two_bone_resource()

    def put(self, fmt, offset, *values):
        struct.pack_into("<" + fmt, self.raw, 16 + offset, *values)

    def write_glb(self, joints=None, names=NATIVE_NAMES):
        document = {"asset": {"version": "2.0"},
                    "nodes": [{"name": name} for name in names],
                    "skins": [{"joints": [0, 1] if joints is None else joints}]}
        body = json.dumps(document).encode()
        body += b" " * (-len(body) % 4)
        self.glb.write_bytes(struct.pack("<4sIII4s", b"glTF", 2, 20 + len(body),
                                         len(body), b"JSON") + body)

    def load(self, expected_glb=None):
        self.path.write_bytes(self.raw)
        return load_rig(self.path, expected_glb)

    def reject(self, keyword):
        with self.assertRaisesRegex(ValueError, keyword):
            self.load()

    def test_metadata_and_joint_order_are_verified_read_only(self):
        self.write_glb()
        glb_before = self.glb.read_bytes()
        rig = self.load(self.glb)
        self.assertEqual(bytes(self.raw), self.path.read_bytes())
        self.assertEqual(glb_before, self.glb.read_bytes())
        self.assertEqual(rig["skeleton_offset"], SKELETON)
        self.assertEqual(rig["virtual_size"], VIRTUAL_SIZE)
        self.assertEqual(rig["physical_size"], PHYSICAL_SIZE)
        self.assertEqual(rig["bone_count"], 2)
        self.assertTrue(rig["glb_joint_order_verified"])
        self.assertEqual([bone["index"] for bone in rig["bones"]], [0, 1])
        self.assertEqual([bone["parent"] for bone in rig["bones"]], [-1, 0])
        self.assertEqual([bone["name_hash"] for bone in rig["bones"]], list(NAME_HASHES))
        self.assertEqual([bone["tag"] for bone in rig["bones"]], list(TAGS))
        self.assertEqual(rig["bones"][1]["translation"], [1., 2., 3.])
        self.assertEqual(rig["bones"][1]["rotation"], [0., 0., 0., 1.])
        self.assertEqual(rig["bones"][1]["scale"], [1., 1., 1.])

    def test_native_only_does_not_claim_glb_validation(self):
        self.assertFalse(self.load()["glb_joint_order_verified"])

    def test_multiple_independent_roots_supported(self):
        self.put("h", PARENTS + 2, -1)
        self.put("h", BONES + 0x50 + 0x46, -1)
        self.put("h", BONES + 0x44, 1)
        self.put("H", BONES + 0x4E, 1)
        self.assertEqual([bone["parent"] for bone in self.load()["bones"]], [-1, -1])

    def test_invalid_version(self):
        struct.pack_into("<I", self.raw, 4, 0x63)
        self.reject("version")

    def test_truncated_decoded_resource(self):
        self.raw.pop()
        self.reject("extent")

    def test_out_of_bounds_pointer_and_extent(self):
        self.put("Q", SKELETON + 0x30, VIRTUAL_BASE + VIRTUAL_SIZE - 64)
        self.reject("inverse bind array")

    def test_physical_pointer_rejected(self):
        self.put("Q", SKELETON + 0x28, 0x60000000 + BONES)
        self.reject("bone array")

    def test_overlapping_arrays_rejected(self):
        self.put("Q", SKELETON + 0x40, VIRTUAL_BASE + BONES)
        self.reject("overlapping")

    def test_unterminated_name_rejected(self):
        self.put("Q", BONES + 0x50 + 0x30, VIRTUAL_BASE + VIRTUAL_SIZE - 16)
        start = 16 + VIRTUAL_SIZE - 16
        self.raw[start:start + 16] = b"A" * 16
        self.reject("unterminated")

    def test_root_name_must_be_native(self):
        self.raw[16 + NAMES[0]] = ord("X")
        self.reject("SKEL_ROOT")

    def test_forward_parent_rejected(self):
        self.put("h", BONES + 0x50 + 0x46, 1)
        self.reject("invalid parent")

    def test_parallel_parent_array_disagreement_rejected(self):
        self.put("h", PARENTS + 2, -1)
        self.reject("parent array disagrees")

    def test_native_index_disagreement_rejected(self):
        self.put("H", BONES + 0x50 + 0x48, 0)
        self.reject("index fields disagree")

    def test_descendant_interval_rejected(self):
        self.put("H", BONES + 0x4E, 1)
        self.reject("descendant interval")

    def test_nonfinite_transform_rejected(self):
        self.put("f", BONES + 0x50 + 0x20, float("nan"))
        self.reject("non-finite TRS")

    def test_nonfinite_inverse_bind_rejected(self):
        self.put("f", INVERSE + 64, float("inf"))
        self.reject("non-finite inverse bind")

    def test_hash_table_metadata_mismatch_rejected(self):
        self.put("I", TABLE + 24, 1)
        self.reject("hash table does not match")

    def test_duplicate_native_tag_key_is_ambiguous(self):
        self.put("H", BONES + 0x50 + 0x4A, TAGS[0])
        self.put("I", TABLE + 24, TAGS[0])
        self.reject("duplicate hash-table key")

    def test_two_valid_skeleton_headers_are_ambiguous(self):
        src = 16 + SKELETON
        dst = 16 + 0x300
        self.raw[dst:dst + 0x70] = self.raw[src:src + 0x70]
        self.reject("multiple valid skeletons")

    def test_reordered_glb_joint_names_rejected(self):
        self.write_glb([1, 0])
        with self.assertRaisesRegex(ValueError, "joint order mismatch"):
            self.load(self.glb)

    def test_missing_glb_joint_rejected(self):
        self.write_glb([0])
        with self.assertRaisesRegex(ValueError, "joint count"):
            self.load(self.glb)

    def test_bad_glb_joint_types_and_bounds_rejected(self):
        for bad in (True, "1", -1, 2):
            with self.subTest(bad=bad):
                self.write_glb([0, bad])
                with self.assertRaisesRegex(ValueError, "index out of bounds"):
                    self.load(self.glb)

    def test_duplicate_glb_joint_index_rejected(self):
        self.write_glb([0, 0])
        with self.assertRaisesRegex(ValueError, "duplicate GLB skin joint"):
            self.load(self.glb)

    def test_glb_truncation_rejected(self):
        self.write_glb()
        self.glb.write_bytes(self.glb.read_bytes()[:-1])
        with self.assertRaisesRegex(ValueError, "complete GLB"):
            self.load(self.glb)


if __name__ == "__main__":
    unittest.main()
