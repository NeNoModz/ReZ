"""Compare exact contiguous raw SRV reads in isolated AMD shadow overlays."""
import argparse
import csv
from collections import Counter
from pathlib import Path
import re
import subprocess

from genesis_shadow_metrics import peak_live

ROOT = Path(__file__).resolve().parents[1]
AMD = ROOT / 'shaders/replace-amd'
FIRST = re.compile(r'uint([234])\((heap_ByteAddressBuffer\(_\d+\))\.Load<uint>\((_\d+) \* 4 \+ 0\)')


def vectorize(source):
    offsets = Counter(re.findall(r'uint (_\d+) = ', source))
    bounded = set(re.findall(r'uint (_\d+) = min\([^;\n]+, 2147483584u\) >> 2u;', source))
    edits = []
    counts = Counter()
    for match in FIRST.finditer(source):
        width, buf, index = match.groups()
        if index not in bounded or offsets[index] != 1:
            continue
        tail = ''.join(f', {buf}.Load<uint>(({index} + {i}u) * 4 + 0)' for i in range(1, int(width))) + ')'
        if not source.startswith(tail, match.end()):
            continue
        edits.append((match.start(), match.end() + len(tail), f'{buf}.Load{width}({index} * 4)'))
        counts[int(width)] += 1
    for start, end, value in reversed(edits):
        source = source[:start] + value + source[end:]
    return source, counts


def metrics(path):
    text = path.read_text()
    masks = re.findall(r' = call .*?@dx.op.rawBufferLoad[^\n]*?, i8 (\d+), i32 (\d+)\)', text)
    if not masks or len(masks) != text.count(' = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad'):
        raise ValueError(f'Unexpected raw load type in {path}')
    if any(int(a) != 4 for _, a in masks):
        raise ValueError('Unexpected alignment')
    return dict(loads=len(masks), words=sum(int(m).bit_count() for m, _ in masks),
                ssa=len(re.findall(r'^  %\d+ = ', text, re.M)),
                traces=text.count('call void @dx.op.rayQuery_TraceRayInline'),
                samples=text.count('call %dx.types.ResRet.f32 @dx.op.sample'),
                proceed=peak_live(text, traversal=True), peak=peak_live(text))


def check_pair(before, after, counts):
    expected = sum((n - 1) * count for n, count in counts.items())
    for field in ('words', 'traces', 'samples'):
        if before[field] != after[field]:
            raise ValueError(f'{field} changed: {before} -> {after}')
    if before['loads'] - after['loads'] != expected:
        raise ValueError(f'Load reduction differs from {expected}: {before} -> {after}')


def compile_shader(dxc, path):
    subprocess.run([dxc, '-I', AMD, '-T', 'cs_6_6', '-O3', '-Qstrip_reflect',
                    '-Fc', path.with_suffix('.ll'), '-Fo', path.with_suffix('.dxil'), path], check=True)


def study(root, dxc):
    import sys
    from genesis_pixels import PIXELS
    from check_genesis_shadow import check, sample_math
    from build_genesis_shadow import loads, halves
    from genesis_pixels import pixels
    writer = csv.writer(sys.stdout, lineterminator='\n')
    paths = sorted((root / 'combined/replace-amd').glob('*.compute.hlsl'))
    if len(paths) != 20 or {p.name[:4] for p in paths} != set(PIXELS):
        raise ValueError('Generate the AMD combined overlays first')
    for i, path in enumerate(paths):
        original = AMD / path.name
        check(original)
        source = pixels(loads(halves(sample_math(original.read_text()))), path.name)
        if source != path.read_text():
            raise ValueError(f'Unexpected source {path}')
        candidate, counts = vectorize(source)
        target = root / 'reads/replace-amd' / path.name
        if dxc:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(candidate)
            for shader in (path, target):
                compile_shader(dxc, shader)
        elif target.read_text() != candidate:
            raise ValueError(f'Unexpected candidate {target}')
        a, b = (metrics(p.with_suffix('.ll')) for p in (path, target))
        check_pair(a, b, counts)
        if i == 0:
            writer.writerow(['shader', 'variant', *a])
        for label, row in [('combined', a), ('reads', b)]:
            writer.writerow([path.name, label, *row.values()])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--dxc', help='Compile both variants. Omit to analyze existing DXIL listings.')
    args = parser.parse_args()
    study(args.out, args.dxc)
