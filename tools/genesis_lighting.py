"""Compile an isolated transmission lighting trial for the two identical shader sets."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
NAME = '1aa247ed3653b616.compute.hlsl'
SHA = '0f9841e25a4a0225ab9e6bd6f9f26446c374c57ea1703af4cdc4194a72a03074'


def candidate(s):
    if hashlib.sha256(s.encode()).hexdigest() != SHA:
        raise ValueError('Recheck the slice logic for this shader version')
    start = s.index('    if (bits == 0u) return false;')
    end = s.index('    return ((bits >> 12u)', start)
    return s[:start] + '''    // An absent low bit or an earlier zero payload both mean lit.
    // Only a complete low mask can require any payload reads.
    if ((bits & 0xfffu) != 0xfffu) return bits != 0u;
    for (uint i = 0u; i < 12u; i++) {
        if (cell_word(cells, first + i + 1u) == 0u) return true;
    }
''' + s[end:]


def build(out, dxc, dxv):
    s = (ROOT / 'shaders/replace-amd' / NAME).read_text()
    if s != (ROOT / 'shaders/replace' / NAME).read_text():
        raise ValueError('Shader sets differ')
    print('variant,ssa,conditional_branches,typed_load_sites,atomics,stores,bytes')
    for label, text in [('original', s), ('candidate', candidate(s))]:
        path = out / label / NAME
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_text(text)
        binary = path.with_suffix('.dxil')
        listing = path.with_suffix('.ll')
        subprocess.run([dxc, '-I', ROOT / 'shaders/replace-amd', '-T', 'cs_6_6', '-O3', '-Qstrip_reflect', '-Fo', binary,
                        '-Fc', listing, path], check=True)
        subprocess.run([dxv, binary], stdout=subprocess.PIPE, check=True)
        ir = listing.read_text()
        counts = (len(re.findall(r'^  %\d+ = ', ir, re.M)), ir.count('br i1 '),
                  ir.count('call %dx.types.ResRet.f32 @dx.op.bufferLoad'),
                  ir.count('call i32 @dx.op.atomicBinOp'), ir.count('call void @dx.op.bufferStore'),
                  binary.stat().st_size)
        print(label, *counts, sep=',')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--dxc', default='dxc')
    parser.add_argument('--dxv', default='dxv')
    a = parser.parse_args()
    build(a.out, a.dxc, a.dxv)
