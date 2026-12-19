"""Offline AMD water-mask experiment. Run python tools/genesis_water.py /path/to/dxc."""
import csv
import hashlib
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SHADER = "07fb4c723c4241ed.compute.hlsl"
SOURCE_SHA = "066c783d587572e9b07e1f16d7bdff295c251f54ea1944c062b55d3e55991d5c"


SHADERS = {
    SHADER: SOURCE_SHA,
    "d72397c79be4bd1a.compute.hlsl": "0b35fc9fc9387da518dde7f9dd712d8470c5a12db6092b2402b4f389f63980bc",
}


def packed(source):
    if hashlib.sha256(source.encode()).hexdigest() not in SHADERS.values():
        raise ValueError("Review changed AMD water source before packing")
    source = source.replace("groupshared uint words[32];",
                            "// Pack the original term and mask into low and high halves.\n"
                            "groupshared uint words[16];")
    source = source.replace("        words[tid.x + 16u] = 0u;\n", "")
    # Keep the bounds-check variant's enclosing branch and both group barriers.
    lines = []
    for line in source.splitlines(keepends=True):
        if 'InterlockedOr(words[tid.x + 16u]' in line:
            continue
        line = line.replace('InterlockedOr(words[tid.x], t << s)',
                            'InterlockedOr(words[tid.x], (t | (bit << 16u)) << s)')
        line = line.replace('uint term_word = words[tid.x];', 'uint term_word = words[tid.x] & 65535u;')
        line = line.replace('uint mask_word = words[tid.x + 16u];', 'uint mask_word = words[tid.x] >> 16u;')
        lines.append(line)
    return ''.join(lines)


def check_columns():
    # OR distributes across disjoint halves. Check every row contribution
    # and every possible 16-bit column in each plane against mixed neighbors.
    for y in range(16):
        for t in range(2):
            for bit in range(2):
                word = (t | (bit << 16)) << y
                if (word & 65535, word >> 16) != (t << y, bit << y):
                    raise AssertionError((y, t, bit))
    for term in range(65536):
        mask = term ^ 0xaaaa
        word = 0
        for y in reversed(range(16)):
            t, bit = (term >> y) & 1, (mask >> y) & 1
            word |= (t | (bit << 16)) << y
        if (word & 65535, word >> 16) != (term, mask):
            raise AssertionError((term, mask))


def measure(dxc, directory, source, shader):
    path = directory / shader
    path.write_text(source)
    binary = directory / "water.dxil"
    assembly = directory / "water.ll"
    subprocess.run([dxc, "-T", "cs_6_6", "-E", "main", "-O3", "-Qstrip_reflect",
                    "-Fo", binary, "-Fc", assembly, path], check=True)
    ir = assembly.read_text()
    words, = re.findall(r"addrspace\(3\) global \[(\d+) x i32\]", ir)
    return (ir.count("atomicrmw or i32 addrspace(3)"), int(words) * 4,
            ir.count("call void @dx.op.barrier(i32 80, i32 9)"),
            ir.count("call void @dx.op.textureStore."), binary.stat().st_size)


def main(dxc):
    check_columns()
    rows = []
    with tempfile.TemporaryDirectory() as directory:
        for shader in SHADERS:
            source = (ROOT / "shaders/replace-amd" / shader).read_text()
            for name, code, count in [("baseline", source, 2), ("packed", packed(source), 1)]:
                metrics = measure(dxc, Path(directory), code, shader)
                if metrics[:4] != (count, count * 64, 2, 2):
                    raise AssertionError((name, metrics))
                rows.append((shader, name, *metrics))
    with (ROOT / "docs/genesis-water.csv").open("w", newline="") as output:
        writer = csv.writer(output, lineterminator="\n")
        writer.writerow(["shader", "variant", "lds_or_per_pixel", "shared_bytes",
                         "group_barriers", "texture_store_sites", "dxil_bytes"])
        writer.writerows(rows)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "dxc")
