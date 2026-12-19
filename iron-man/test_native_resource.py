"""Synthetic decoded fragments only. No game data needed."""
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch

import native_resource as nr


def fixture():
    v = bytearray(0x800)
    p = bytes(range(128))
    header = struct.pack("<4sIII", b"RSC8", 0x1f62, len(v) | 6, len(p) | 2)
    for field, offset in (
        (8, 0x40), (0x18, 0x100), (0x110, 0x200), (0x118, 0x280),
        (0x150, 0x300), (0x210, 0x220), (0x220, 0x230), (0x300, 0x310),
        (0x310, 0x320), (0x328, 0x360), (0x338, 0x380), (0x340, 0x3a0),
        (0x360, 0x400), (0x408, 0x450), (0x440, 0x4a0), (0x490, 0x500),
        (0x4a0, 0x640),
    ):
        struct.pack_into("<Q", v, field, 0x50000000 + offset)
    for field in (0x218, 0x308, 0x30a, 0x330, 0x332, 0x356):
        struct.pack_into("<H", v, field, 1)
    v[0x351] = 1
    v[0x48:0x4a] = bytes((2, 1))
    for buffer, start in ((0x450, 0), (0x640, 64)):
        struct.pack_into("<IH", v, buffer + 8, 16, 4)
        struct.pack_into("<Q", v, buffer + 24, 0x60000000 + start)
    return nr.Resource(header, v, p)


class TestResource(unittest.TestCase):
    def test_root_chain(self):
        info = nr.inspect_template(fixture())
        self.assertEqual([info[k] for k in ("drawable", "model", "geometry", "vb",
                         "decl", "meshletwrapper", "meshletbuffer", "meshlet_data")],
                         [0x100, 0x320, 0x400, 0x450, 0x500, 0x4a0, 0x640, 64])
        self.assertEqual((info["virtual_pages"], info["physical_pages"]), (2, 1))
        self.assertFalse(info["runtime_page_valid"] or info["material_valid"] or info["game_ready"])

    def test_no_scanning_for_unreachable_drawable(self):
        r = fixture()
        # Leave the valid drawable at 0x100 but point the root at a blank record.
        struct.pack_into("<Q", r.virtual, 0x18, 0x50000700)
        with self.assertRaises(ValueError):
            nr.inspect_template(r)

    def test_bad_chain(self):
        for field, value in ((8, 0), (0x18, 0x500007f0), (0x110, 0), (0x118, 0),
                             (0x150, 0), (0x300, 0), (0x310, 0), (0x328, 0),
                             (0x360, 0), (0x408, 0), (0x440, 0), (0x4a0, 0),
                             (0x490, 0x50000700), (0x468, 0x50000000),
                             (0x658, 0x60000050), (0x338, 0x500007f0)):
            with self.subTest(field=field):
                r = fixture()
                struct.pack_into("<Q", r.virtual, field, value)
                with self.assertRaises(ValueError):
                    nr.inspect_template(r)

    def test_counts_palette_shader(self):
        for field in (0x218, 0x308, 0x30a, 0x330, 0x332, 0x356, 0x351, 0x3a0):
            with self.subTest(field=field):
                r = fixture()
                r.virtual[field] = 0 if field == 0x218 else 5
                with self.assertRaises(ValueError):
                    nr.inspect_template(r)

    def test_growth_and_reparse(self):
        r = fixture()
        before = r.serialize()
        self.assertEqual(r.append_virtual(b"abc"), 0x50000800)
        self.assertEqual(r.append_virtual(bytes(17)), 0x50000810)
        self.assertEqual(r.append_physical(b"xyz"), 0x60000080)
        r.patch_virtual(0x810, b"new")
        after = r.serialize()
        self.assertEqual(after[:16], struct.pack("<4sIII", b"RSC8", 0x1f62, 0x836, 0x92))
        self.assertEqual(after[16:0x810], before[16:0x810])
        self.assertEqual(after[0x840:0x8c0], before[0x810:])
        with tempfile.TemporaryDirectory() as directory:
            file = Path(directory) / "synthetic.zft"
            file.write_bytes(after)
            reopened = nr.Resource.read(file)
            self.assertEqual(reopened.serialize(), after)
            self.assertEqual(nr.inspect_template(reopened)["meshlet_data"], 64)
            for bad in (after[:15], after[:-1], after + b"x", b"xxxx" + after[4:]):
                file.write_bytes(bad)
                with self.assertRaises(ValueError):
                    nr.Resource.read(file)

    def test_patch_and_cap_limits(self):
        r = fixture()
        r.allow_patch(0x120, 4)
        r.patch_virtual(0x120, b"abcd")
        self.assertEqual(r.serialize()[0x130:0x134], b"abcd")
        for at in (-1, 0x11f, 0x121, 0x800):
            with self.assertRaises(ValueError):
                r.patch_virtual(at, b"abcd")
        with patch.object(nr, "MAX_VIRTUAL", len(r.virtual)), patch.object(
                nr, "MAX_PHYSICAL", len(r.physical)):
            for append in (r.append_virtual, r.append_physical):
                with self.assertRaises(ValueError):
                    append(b"X")
        for arena in (r.virtual, r.physical):
            arena[1] ^= 1
            with self.assertRaises(ValueError):
                r.serialize()
            arena[1] ^= 1


if __name__ == "____main__":
    unittest.main()
