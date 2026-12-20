"""Offline BGRA conversion tests, with synthetic PNG and GLB only."""
import io
import json
from pathlib import Path
import tempfile
import unittest

import numpy as np
from PIL import Image

from o6_textures import bake_rgba, bgra_bytes, registry_colour, stage, validate
from test_stage_native_materials import fixture


class TextureTests(unittest.TestCase):
    def test_base_linear_factor_alpha_and_bgra(self):
        src = np.array([[[128, 128, 255, 128]]], dtype=np.uint8)
        material = {"alphaMode": "BLEND", "pbrMetallicRoughness": {"baseColorFactor": [.5, 1, 0, .5]}}
        rgba = bake_rgba(src, material, "albedo")
        self.assertEqual(rgba.tolist(), [[[92, 128, 0, 64]]])
        self.assertEqual(bgra_bytes(rgba), bytes([0, 128, 92, 64]))
        self.assertEqual(registry_colour(rgba), 0xff00805c)
        material["alphaMode"] = "OPAQUE"
        self.assertEqual(int(bake_rgba(src, material, "albedo")[0, 0, 3]), 255)
        material["alphaMode"] = "MASK"
        self.assertEqual(int(bake_rgba(src, material, "albedo")[0, 0, 3]), 0)

    def test_pbr_and_emissive(self):
        src = np.array([[[255, 128, 200, 0]]], dtype=np.uint8)
        material = {"pbrMetallicRoughness": {"metallicFactor": .5, "roughnessFactor": .25},
                    "emissiveFactor": [.5, 1, 0]}
        self.assertEqual(bake_rgba(src, material, "metallicRoughness").tolist(), [[[0, 32, 100, 255]]])
        self.assertEqual(bake_rgba(src, material, "emissive").tolist(), [[[188, 128, 0, 255]]])
        self.assertEqual(bake_rgba(src, {}, "emissive").tolist(), [[[0, 0, 0, 255]]])

    def test_stage_rows_manifest_and_validation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            png = io.BytesIO()
            im = Image.new("RGBA", (1, 2))
            im.putdata([(1, 2, 3, 4), (250, 30, 100, 120)])
            im.save(png, format="PNG")
            glb = root/"source.glb"
            dest = root/"sidecars"
            fixture(glb, png.getvalue())
            report = stage(glb, dest)
            self.assertEqual(report, json.loads((dest/"texture-manifest.json").read_text()))
            self.assertEqual(len(report["textures"]), 6)
            first = report["materials"][0]["roles"]["albedo"]
            self.assertEqual((dest/first["file"]).read_bytes(), bytes([3, 2, 1, 255, 100, 30, 250, 255]))
            glass = report["materials"][1]["roles"]["albedo"]
            self.assertEqual((dest/glass["file"]).read_bytes(), bytes([255, 255, 255, 0]))
            self.assertTrue(validate(dest, report))
            with self.assertRaises(ValueError):
                stage(glb, dest)
            (dest/first["file"]).write_bytes(bytes(8))
            with self.assertRaises(ValueError):
                validate(dest, report)


if __name__ == "__main__":
    unittest.main()
