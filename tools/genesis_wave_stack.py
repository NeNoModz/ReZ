"""Evaluate wave simplification on top of previously verified AMD read candidates."""
import argparse
import csv
from pathlib import Path
import sys

from genesis_pixels import PIXELS
from genesis_reads import compile_shader, vectorize
from genesis_shadow_metrics import peak_live
from genesis_wave import simplify, metrics


def evaluate(root, waves, dxc):
    paths = sorted((root / 'reads/replace-amd').glob('*.compute.hlsl'))
    if len(paths) != 20 or {p.name[:4] for p in paths} != set(PIXELS):
        raise ValueError('Expected all 20 read trials')
    writer = csv.writer(sys.stdout, lineterminator='\n')
    writer.writerow(['shader', 'variant', 'ssa', 'countbits', 'ballots', 'branches', 'traces',
                     'live_at_proceed', 'peak_live'])
    for p in paths:
        candidate = waves / 'stack' / p.name
        ref = root / 'combined/replace-amd' / p.name
        if vectorize(ref.read_text())[0] != p.read_text():
            raise ValueError(p)
        expected = simplify(p.read_text())
        if dxc:
            candidate.parent.mkdir(parents=True, exist_ok=True)
            candidate.write_text(expected)
            compile_shader(dxc, candidate)
        if candidate.read_text() != expected:
            raise ValueError(candidate)
        for label, source in [('reads', p), ('stack', candidate)]:
            f = source.with_suffix('.ll')
            row = metrics(f)
            text = f.read_text()
            invariants = [row[k] for k in ('traces', 'barriers', 'stores')] + [
                text.count('call %dx.types.ResRet.f32 @dx.op.sample'),
                text.count('call %dx.types.ResRet.i32 @dx.op.rawBufferLoad')]
            if label == 'reads':
                original = invariants
            if invariants != original:
                raise ValueError((source, invariants, original))
            writer.writerow([p.name, label, *(row[k] for k in ('ssa', 'countbits', 'ballots', 'branches', 'traces')),
                             peak_live(text, traversal=True), peak_live(text)])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('waves', type=Path)
    parser.add_argument('--dxc')
    args = parser.parse_args()
    evaluate(args.root, args.waves, args.dxc)
