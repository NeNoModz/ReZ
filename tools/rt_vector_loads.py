"""Generate an isolated AMD shader overlay for a DXC comparison of triangle loads.

Run python tools/rt_vector_loads.py --out <new directory>. No installed pack changes.
"""
import argparse
import hashlib
from pathlib import Path
import re
import struct
import unittest

AMD = Path(__file__).resolve().parents[1] / "shaders/replace-amd"
# Audited source hashes after newline normalization and exact scalar triple counts.
SOURCES = {
    "381ef16494cc782d": (12, "4dd474cee04d7518258033dd29244836841b7a0a04f977ce8983e9a26b63cf39"),
    "41d9434155880e8a": (6, "159124de6cea4c08b6dd8fee189e00dc051016019420f0f5c583699373f4e01a"),
    "6d7fe7745ab9c6d8": (8, "add10c8de2129b366470c128684ef606912177db36ea3c91379676b84753f821"),
    "0fa0a1fcb90a8d21": (4, "23a0b50ea72d07f4d374ebb82e11dc91826a03da209e14aeb1ea8d1285a6ec22"),
    "8e5d070d8d4793ea": (12, "3e1970307d34d0695d66bc10bc85c9d3ac96ab340d558149366eb631f473c96b"),
    "08e50a381bf0a55d": (4, "7b1772e92b79c432efe473822de115f77ed2927e7f709890a7a45c49d14ff5b4"),
}
TRIPLE = re.compile(
    r"^(?P<indent> *)(?P<assign>(?:uint _\d+ = \(?rt_pool\.Load\(.+;\n(?P=indent)){3})"
    r"(?P<target>float3 _\d+ = asfloat\()uint3\((?P<args>.+)\)\);$"
    r"|^(?P<inline> *float3 _\d+ = asfloat\()uint3\(\(rt_pool\.Load\(.+\)\);$", re.M
)
LOAD = re.compile(r"rt_pool\.Load\((rq\d+_tri) \+ (\d+)u(?: \+ (\d+)u)?\)")


def vectorize(match):
    if match["assign"]:
        names = re.findall(r"uint (_\d+) =", match["assign"])
        if ", ".join(names) != match["args"]:
            raise ValueError("Unexpected vertex component order")
    loads = [(base, int(a) + int(b or 0)) for base, a, b in LOAD.findall(match[0])]
    base, offset = loads[0]
    if offset not in (0, 12, 24) or loads != [(base, offset + i) for i in (0, 4, 8)]:
        raise ValueError(f"Unexpected triangle offsets {loads}")
    prefix = match["inline"] or match["indent"] + match["target"]
    return f"{prefix}rt_pool.Load3({base} + {offset}u));"


def generate(out):
    copies = {}
    for shader, (expected, digest) in SOURCES.items():
        path = AMD / f"{shader}.compute.hlsl"
        source = path.read_text(encoding="utf-8")
        if hashlib.sha256(source.encode()).hexdigest() != digest:
            raise ValueError(f"Review changed shader {path.name} before transforming")
        result, count = TRIPLE.subn(vectorize, source)
        if count != expected or "rt_pool.Load(rq" in result:
            raise ValueError(f"{path.name} expected {expected} triples, found {count}")
        copies[path.name] = result
    out.mkdir(parents=True, exist_ok=False)
    (out / "rt_geometry.hlsli").write_bytes((AMD / "rt_geometry.hlsli").read_bytes())
    for name, text in copies.items():
        (out / name).write_text(text, encoding="utf-8")
    print(f"Generated {len(copies)} shaders with 46 scalar triples replaced in {out}")


class TriangleTests(unittest.TestCase):
    def test_exact_bytes(self):
        # rt.rs copy_len and TRIANGLES use a dword header and 36 bytes per triangle.
        # Test all 4-byte residues modulo 16, including the last vertex at end of storage.
        words = [0, 0x80000000, 0x7fc12345, 0x7f800000, 0xff800000, 1, 2, 3, 0xffffffff]
        for start in (0, 4, 8, 12, 65532):
            pool = bytes(start) + struct.pack("<9I", *words)
            for offset in (0, 12, 24):
                at = start + offset
                scalar = tuple(struct.unpack_from("<I", pool, at + i)[0] for i in (0, 4, 8))
                self.assertEqual(scalar, struct.unpack_from("<3I", pool, at))
            with self.assertRaises(struct.error):
                struct.unpack_from("<4I", pool, start + 24)

    def test_last_triangle(self):
        # Place a full allocation at the 4095 MiB limit without allocating it here.
        limit = 4095 << 20
        for counts in ((1,), (0, 2, 0, 1), (3, 0, 0), (1, 2, 3, 4)):
            header = 4 * (len(counts) + 2)
            size = header + 36 * sum(counts)
            copy = limit - ((size + 15) & ~15)
            for geometry, count in enumerate(counts):
                first = sum(counts[:geometry])
                for primitive in range(count):
                    tri = copy + header + 36 * (first + primitive)
                    self.assertEqual(tri % 4, 0)
                    self.assertLessEqual(tri + 24 + 12, copy + size)
                    self.assertLessEqual(tri + 36, limit)

    def test_reject_bad_triples(self):
        inline = "float3 _1 = asfloat(uint3(" + ", ".join(
            f"(rt_pool.Load(rq1_tri + {i}u))" for i in (24, 28, 32)) + "));"
        self.assertEqual(TRIPLE.sub(vectorize, inline), "float3 _1 = asfloat(rt_pool.Load3(rq1_tri + 24u));")
        for bad in (inline.replace("32u", "36u"), inline.replace("rq1", "rq2", 1)):
            with self.assertRaises(ValueError):
                TRIPLE.sub(vectorize, bad)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True, help="New directory for the overlay")
    options = parser.parse_args()
    if not unittest.main(argv=["rt_vector_loads"], exit=False).result.wasSuccessful():
        raise SystemExit(1)
    generate(options.out)
