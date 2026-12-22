"""Compare Alpha 1 replacement binaries with the paired mask zero test."""
import argparse
import csv
from pathlib import Path
import re
import shutil
import tempfile
import zipfile

from build_genesis_ii import build, sources
from genesis_wave import metrics

TARGETS = {'0f9382de73901605', 'ca91c1392fd098a4', 'd5f6125b52723fc9', 'f76abe011ea678b3'}
PAIR = re.compile(r'\(countbits\((_[0-9]+)\) \+ countbits\((_[0-9]+)\)\) != 0u(?=\))')


def simplify(text):
    # Both operands are uint locals already loaded before the group barrier.
    # The sum of two 32-bit population counts is at most 64.
    return PAIR.subn(r'(\1 | \2) != 0u', text)


def candidates(src):
    result = {}
    for name, text in src.items():
        changed, n = simplify(text)
        if n:
            if n != 1 or name.split('.')[0] not in TARGETS:
                raise ValueError(name)
            result[name] = changed
    if len(result) != len(TARGETS):
        raise ValueError('Expected all four paired masks')
    return result


def compare(root, archive, dxc, dxv):
    original = sources()
    trial = candidates(original)
    baseline = {name: original[name] for name in trial}
    rows = []
    for label, shaders in [('alpha1', baseline), ('alpha2', trial)]:
        folder = root / label
        folder.mkdir()
        for binary in build(folder, dxc, dxv, src=shaders):
            name = binary.relative_to(folder).as_posix()
            if label == 'alpha1' and archive.read(name) != binary.read_bytes():
                raise ValueError(f'Alpha 1 binary mismatch for {name}')
            rows.append(dict(shader=name, version=label, **metrics(binary.with_suffix('.ll'))))
    if len(rows) != 16:
        raise ValueError('Expected eight paired variants')
    for a, b in zip(rows[:8], rows[8:]):
        for key in a.keys() - {'version', 'countbits', 'ssa', 'bytes'}:
            if a[key] != b[key]:
                raise ValueError((key, a, b))
        if b['ssa'] >= a['ssa'] or b['countbits'] != a['countbits'] - 2:
            raise ValueError((a, b))
    return rows


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('archive', type=Path)
    parser.add_argument('report', type=Path)
    parser.add_argument('--dxc', default='dxc')
    parser.add_argument('--dxv', default='dxv')
    parser.add_argument('--output', type=Path, help='New directory for the eight validated trial binaries')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp, zipfile.ZipFile(args.archive) as archive:
        rows = compare(Path(tmp), archive, args.dxc, args.dxv)
        if args.output:
            shutil.copytree(Path(tmp) / 'alpha2' / 'shader-replace-amd',
                            args.output, ignore=shutil.ignore_patterns('*.ll'))
    with args.report.open('w', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=rows[0], lineterminator='\n')
        writer.writeheader()
        writer.writerows(rows)
