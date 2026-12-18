import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch
from inspect_suit import inspect


class IntakeTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.path = Path(self.temp.name) / "suit.glb"
        self.doc = {"asset": {"version": "2.0"}, "nodes": [{"name": "Chest"}, {"name": "Faceplate"}],
                    "skins": [{"joints": [0, 1]}], "materials": [{"name": "Red metal"}],
                    "accessors": [{"count": 6}], "meshes": [{"primitives": [{"indices": 0,
                    "attributes": {"POSITION": 0, "JOINTS_0": 0, "WEIGHTS_0": 0}}]}]}

    def tearDown(self):
        self.temp.cleanup()

    def write(self):
        body = json.dumps(self.doc).encode()
        body += b" " * (-len(body) % 4)
        self.path.write_bytes(struct.pack("<4sIIII", b"glTF", 2, 20 + len(body), len(body), 0x4E4F534A) + body)

    def test_intake_never_claims_game_ready(self):
        self.write(); before = self.path.read_bytes(); report = inspect(self.path)
        self.assertEqual(report["triangles"], 2)
        self.assertEqual(report["joints"], 2)
        self.assertEqual(report["faceplate_candidates"], ["Faceplate"])
        self.assertFalse(report["game_ready"])
        self.assertEqual(self.path.read_bytes(), before)

    def test_static_suit_reports_missing_rig(self):
        self.doc["skins"] = []; self.write()
        self.assertTrue(any("rig" in x for x in inspect(self.path)["preparation_needed"]))

    def test_truncation_rejected(self):
        self.write(); self.path.write_bytes(self.path.read_bytes()[:-1])
        with self.assertRaises(ValueError): inspect(self.path)

    def test_external_urls_and_traversal_rejected(self):
        for uri in ("https://example.org/model.bin", "../secret.bin", "%2e%2e/secret.bin", "C:/secret.bin"):
            self.doc["buffers"] = [{"uri": uri}]; self.write()
            with self.assertRaises(ValueError): inspect(self.path)

    def test_missing_texture_rejected(self):
        self.doc["images"] = [{"uri": "missing.png"}]; self.write()
        with self.assertRaises(ValueError): inspect(self.path)

    def test_cycle_rejected(self):
        self.doc["nodes"][0]["children"] = [1]; self.doc["nodes"][1]["children"] = [0]; self.write()
        with self.assertRaises(ValueError): inspect(self.path)

    def test_nonfinite_transform_rejected(self):
        self.doc["nodes"][0]["scale"] = [float("nan"), 1, 1]; self.write()
        with self.assertRaises(ValueError): inspect(self.path)

    def test_bad_joint_rejected(self):
        self.doc["skins"][0]["joints"] = [50]; self.write()
        with self.assertRaises(ValueError): inspect(self.path)

    def test_binary_bounds_rejected(self):
        self.doc["buffers"] = [{"byteLength": 128}]; self.write()
        with self.assertRaises(ValueError): inspect(self.path)

    def test_large_embedded_assets_are_streamed_and_source_is_identified(self):
        self.doc["asset"]["extras"] = {"title": "Iron-Man Mark 85 | Rigged", "author": "Artist",
                                        "license": "CC-BY-4.0", "source": "https://example.org/model"}
        body = json.dumps(self.doc).encode()
        body += b" " * (-len(body) % 4)
        length = 130 << 20  # Larger than the old 128 MiB limit; sparse test file.
        size = 28 + len(body) + length
        with self.path.open("wb") as stream:
            stream.write(struct.pack("<4sIIII", b"glTF", 2, size, len(body), 0x4E4F534A))
            stream.write(body)
            stream.write(struct.pack("<I4s", length, b"BIN\x00"))
            stream.seek(length - 1, 1); stream.write(b"\x00")
        with patch.object(Path, "read_bytes", side_effect=AssertionError("Whole-model read")):
            report = inspect(self.path)
        self.assertEqual(report["bytes"], size)
        self.assertEqual(report["asset_title"], "Iron-Man Mark 85 | Rigged")
        self.assertEqual(report["provenance"]["author"], "Artist")
        self.assertEqual(report["joint_names"], ["Chest", "Faceplate"])
        self.assertFalse(report["game_ready"])

    def test_duplicate_binary_chunks_rejected(self):
        self.write()
        raw = self.path.read_bytes() + struct.pack("<I4sI", 4, b"BIN\x00", 0) * 2
        raw = raw[:8] + struct.pack("<I", len(raw)) + raw[12:]
        self.path.write_bytes(raw)
        with self.assertRaisesRegex(ValueError, "Duplicate"): inspect(self.path)


if __name__ == "__main__":
    unittest.main()
