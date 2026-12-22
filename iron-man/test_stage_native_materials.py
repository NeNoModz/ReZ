"""Source material intake tests using a generated one-pixel PNG."""
import hashlib
import json
from pathlib import Path
import struct
import tempfile
import unittest
import zlib

from stage_native_materials import stage


def png(width=1, color=6):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind+data))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width,1,8,color,0,0,0))
            + chunk(b"IDAT", zlib.compress(bytes(5))) + chunk(b"IEND", b""))


def fixture(path, data, mutate=lambda d: None):
    image = {"bufferView": 0, "mimeType": "image/png"}
    doc = dict(asset={"version": "2.0"}, buffers=[dict(byteLength=len(data))],
               bufferViews=[dict(buffer=0, byteLength=len(data))], images=[image, image.copy()],
               textures=[dict(source=0), dict(source=1)],
               materials=[dict(name="Lights", emissiveTexture=dict(index=1),
                               pbrMetallicRoughness=dict(baseColorTexture=dict(index=0))),
                          dict(name="Glass", alphaMode="MASK",
                               pbrMetallicRoughness=dict(baseColorFactor=[1,1,1,0])),
                          dict(name="Silver", extensions={"KHR_materials_specular": {"specularFactor": .4}}),
                          {}, {}, {}])
    mutate(doc)
    encoded = json.dumps(doc).encode()
    encoded += b" "*(-len(encoded)%4)
    data += bytes(-len(data)%4)
    body = struct.pack("<I4s", len(encoded), b"JSON")+encoded+struct.pack("<I4s",len(data),b"BIN\0")+data
    path.write_bytes(struct.pack("<4sII", b"glTF", 2, len(body)+12)+body)
    return doc


class SourceMaterialTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.source = Path(directory.name)/"scene.glb"
        self.dest = Path(directory.name)/"staged"

    def test_shared_image_and_metadata(self):
        doc = fixture(self.source, png())
        original = self.source.read_bytes()
        result = stage(self.source, self.dest)
        self.assertEqual(result, json.loads((self.dest/"manifest.json").read_text()))
        self.assertEqual(result["source_glb_sha256"], hashlib.sha256(original).hexdigest())
        self.assertEqual(result["materials"], doc["materials"])
        self.assertEqual([u["role"] for u in result["uses"]], ["baseColor", "emissive"])
        self.assertEqual(result["warnings"], [])
        self.assertFalse(result["game_ready"] or result["native_textures_written"])
        self.assertEqual(result["unique_images"], 1)
        file, = self.dest.glob("*.png")
        self.assertEqual(file.read_bytes(), png())
        self.assertEqual(result["images"][1]["sha256"], hashlib.sha256(png()).hexdigest())
        with self.assertRaises(ValueError):
            stage(self.source, self.dest)
        self.assertEqual(self.source.read_bytes(), original)

    def test_conflicting_uses(self):
        fixture(self.source, png(), lambda d: d["materials"][2].update(normalTexture={"index":1}))
        report = stage(self.source, self.dest)
        self.assertEqual({u["color_space"] for u in report["uses"]}, {"linear", "sRGB"})
        self.assertEqual(len(report["warnings"]), 1)

    def test_rejected_views_and_links(self):
        for mutation in (lambda d: d["images"][0].update(uri="outside.png"),
                         lambda d: d["buffers"][0].update(uri="source.bin"),
                         lambda d: d["images"][0].update(mimeType="image/jpeg"),
                         lambda d: d["images"][0].update(bufferView=-1),
                         lambda d: d["bufferViews"][0].update(byteOffset=1),
                         lambda d: d["bufferViews"][0].update(buffer=1),
                         lambda d: d["textures"][0].update(source=2),
                         lambda d: d["materials"][0].update(normalTexture={"index":99})):
            fixture(self.source, png(), mutation)
            with self.assertRaises(ValueError):
                stage(self.source, self.dest)
            self.assertFalse(self.dest.exists())

    def test_invalid_png(self):
        for data in (png(8193), png(color=3), png()[:-1]+b"X", png()[8:], png()[:-12]):
            fixture(self.source, data)
            with self.assertRaises(ValueError):
                stage(self.source, self.dest)
            self.assertFalse(self.dest.exists())


if __name__ == "__main__":
    unittest.main()
