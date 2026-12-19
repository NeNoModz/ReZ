"""Isolated wave32 experiments for the AMD compute pack."""
from pathlib import Path
import re
import subprocess

from genesis_shadow_metrics import peak_live

AMD = Path(__file__).resolve().parents[1] / 'shaders/replace-amd'
PREFIX = re.compile(r'countbits\(\((WaveGetLaneIndex\(\)|_\d+) >= 32u\) \? 4294967295u : \(\(1u << \(\1 & 31u\)\) - 1u\)\)')


def simplify(source):
    if not re.search(r'^\[WaveSize\(32\)\]', source, re.M):
        return source

    def rank(m):
        arg = m[1]
        if arg == 'WaveGetLaneIndex()':
            return arg
        if re.search(r'\buint ' + arg + r'\b', source):
            return f'min({arg}, 32u)'
        return m[0]

    source = PREFIX.sub(rank, source)
    source = source.replace('firstbitlow(WaveActiveBallot(true).x) == WaveGetLaneIndex()', 'WaveIsFirstLane()')
    source = re.sub(r'WaveReadLaneAt\((_\d+), firstbitlow\(WaveActiveBallot\(true\).x\)\)', r'WaveReadLaneFirst(\1)', source)
    source = re.sub(r'countbits\((_\d+\.x)\)(?= (?:!=|==) 0u\b)', r'\1', source)
    # Match complete, balanced ballot calls only. Preserve predicates and control flow.
    start = 'countbits(WaveActiveBallot('
    for m in reversed(list(re.finditer(re.escape(start), source))):
        j = m.end()
        depth = 1
        while depth:
            depth += (source[j] == '(') - (source[j] == ')')
            j += 1
        if not source.startswith('.x)', j):
            continue
        pred = source[m.end():j-1]
        end = j + 3
        if source.startswith(' != 0u', end):
            source = source[:m.start()] + f'WaveActiveAnyTrue({pred})' + source[end+6:]
        else:
            source = source[:m.start()] + f'WaveActiveCountBits({pred})' + source[end:]
    return source


def compile_one(dxc, root, p):
    s = p.read_text()
    t = simplify(s)
    if s == t:
        return
    for label, text in [('base', s), ('wave', t)]:
        f = root / label / p.name
        f.parent.mkdir(exist_ok=True, parents=True)
        f.write_text(text)
        subprocess.run([dxc, '-T', 'cs_6_6', '-O3', '-Qstrip_reflect', '-I', AMD,
                        '-Fc', f.with_suffix('.ll'), '-Fo', f.with_suffix('.dxil'), f], check=True)


def metrics(f):
    s = f.read_text()
    if '; WaveSize=32' not in s:
        raise ValueError(f'Unexpected wave size in {f}')
    return dict(ssa=len(re.findall(r'^  %\d+ = ', s, re.M)),
                countbits=s.count('; Countbits('), ballots=s.count('; WaveActiveBallot('),
                native_counts=s.count('; WaveAllBitCount('), any_true=s.count('; WaveAnyTrue('),
                first=s.count('; WaveIsFirstLane('),
                branches=s.count('br i1 '), traces=s.count('call void @dx.op.rayQuery_TraceRayInline'),
                barriers=s.count('call void @dx.op.barrier('),
                stores=len(re.findall(r'call void @dx.op.(?:rawBuffer|texture|buffer)Store', s)),
                bytes=f.with_suffix('.dxil').stat().st_size)


def report(root, files):
    import csv
    import sys
    writer = csv.writer(sys.stdout, lineterminator='\n')
    for i, p in enumerate(files):
        rows = []
        for label in ('base', 'wave'):
            f = root / label / p.name
            s = p.read_text()
            expected = s if label == 'base' else simplify(s)
            if f.read_text() != expected:
                raise ValueError(f)
            listing = f.with_suffix('.ll')
            row = metrics(listing)
            row['peak_live'] = peak_live(listing.read_text())
            rows.append(row)
        if any(rows[0][k] != rows[1][k] for k in ('traces', 'barriers', 'stores')):
            raise ValueError(f'Check compiled side effects in {p.name}')
        if not i:
            writer.writerow(['shader', 'variant', *rows[0]])
        for label, row in zip(('base', 'wave'), rows):
            writer.writerow([p.name, label, *row.values()])


def check():
    import random
    rng = random.Random(7800)
    for n in [*range(65), 0xffffffff, 0x80000000, 0x7fffffff]:
        mask = 0xffffffff if n >= 32 else (1 << (n & 31)) - 1
        assert mask.bit_count() == min(n, 32)
    # Include every singleton, sparse active masks and mixed predicates.
    for active in [1 << i for i in range(32)] + [0xffffffff] + [rng.randint(1, 0xffffffff) for _ in range(65536)]:
        lanes = [i for i in range(32) if active >> i & 1]
        first = (active & -active).bit_length() - 1
        assert first == lanes[0]
        predicate = rng.getrandbits(32)
        votes = active & predicate
        expected = sum((predicate >> i) & 1 for i in lanes)
        assert votes.bit_count() == expected and bool(votes) == (expected != 0)
    assert simplify('countbits(WaveActiveBallot(true).x)') == 'countbits(WaveActiveBallot(true).x)'


if __name__ == '__main__':
    import argparse
    from concurrent.futures import ThreadPoolExecutor
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--dxc', help='Omit to analyze previously generated listings')
    args = parser.parse_args()
    check()
    files = sorted(p for p in AMD.glob('*.compute.hlsl') if simplify(p.read_text()) != p.read_text())
    if args.dxc:
        with ThreadPoolExecutor(2) as pool:
            list(pool.map(lambda p: compile_one(args.dxc, args.out, p), files))
    report(args.out, files)
