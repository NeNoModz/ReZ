import json
from pathlib import Path
import struct
import tempfile
import unittest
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


if __name__ == "__main__":
    unittest.main()
