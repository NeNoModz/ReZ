"""Generate separate Genesis II shadow overlays. Optionally compile the variants with DXC."""
import argparse
from pathlib import Path
import re
import subprocess

from genesis_pixels import pixels
from check_genesis_shadow import ROOT, check, sample_math


def halves(source):
    """Keep the original high half and its rounding. Drop the discarded low half."""
    lines = source.splitlines(True)
    suffix = ' << 16u)) >> 16u) & 65535u;'
    for i, line in enumerate(lines):
        if '32256u' not in line or not line.rstrip().endswith(suffix):
            continue
        lhs, expr = line.rstrip()[:-len(suffix)].split(' = ')
        pos = expr.index(' | ((((b', expr.index('32768u'))
        y = expr[pos + 4:]
        assert y.count('(') == y.count(')')
        # Some passes interleave unrelated address calculations before the pack.
        k = next(j for j in range(i - 1, i - 35, -1) if ".x);" in lines[j] and "asuint(" in lines[j])
        names = [re.match(r'\s*uint (b\d+) = ', s)[1] for s in lines[k:k + 10]]
        end = next(j for j in range(i + 1, len(lines)) if lines[j].strip() == '}')
        retained = ''.join(lines[k + 10:i]) + y + ''.join(lines[i + 1:end])
        assert not re.search(r'\b(?:' + '|'.join(names) + r')\b', retained)
        lines[k:k + 10] = [''] * 10
        lines[i] = lhs + ' = ' + y + ' & 65535u;' + line[len(line.rstrip()):]
    return ''.join(lines)


def loads(source):
    """Remove exact inverse bitcasts around scalar uint loads only."""
    pattern = r'\basuint\(asfloat\((?:table_lists|view_shifts|heap_ByteAddressBuffer\(\w+\))\.Load<uint>\('

    def simplify(line):
        for m in reversed(list(re.finditer(pattern, line))):
            start = m.start() + len('asuint(asfloat(')
            depth = 1
            j = m.end()
            while depth:
                depth += (line[j] == '(') - (line[j] == ')')
                j += 1
            assert line[j:j + 2] == '))'
            line = line[:m.start()] + line[start:j] + line[j + 2:]
        return line

    return ''.join(simplify(line) if 'asuint(asfloat(' in line else line
                   for line in source.splitlines(True))


def build(out, dxc):
    for folder in ('replace', 'replace-amd'):
        count = 0
        for path in sorted((ROOT / 'shaders' / folder).glob('*.compute.hlsl')):
            base = path.read_text(encoding='utf-8')
            if 'RTShadowTrace' not in base:
                continue
            check(path)
            count += 1
            math = sample_math(base)
            variants = dict(base=base, math=math, conv=loads(halves(base)), both=loads(halves(math)))
            if folder == 'replace-amd':
                variants['pixel'] = pixels(base, path.name)
                variants['combined'] = pixels(variants['both'], path.name)
            for label, text in variants.items():
                target = out / label / folder / path.name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(text, encoding='utf-8')
                if dxc:
                    subprocess.run([dxc, '-I', path.parent, '-T', 'cs_6_6', '-O3', '-Qstrip_reflect',
                                    '-Fc', target.with_suffix('.ll'), '-Fo', target.with_suffix('.dxil'),
                                    target], check=True)
        assert count == 20


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--dxc')
    args = parser.parse_args()
    build(args.out, args.dxc)
