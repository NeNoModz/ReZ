"""Rank observed top-40 GPU timings in one Genesis I REZ_CARD_TIMES log."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
import re
import sys

DOCS = Path(__file__).resolve().parents[1] / 'docs'
REPORT = re.compile(
    r"the card's time by what ran \(REZ_CARD_TIMES\), per frame over (\d+) frames: "
    r".*?([0-9.]+) marks not taken .*?the longest stretch in ms\): (.*?); the draws of all pipelines")
ENTRY = re.compile(r'(.+) (\d+\.\d+) \(\d+\.\d+, (\d+\.\d+)\)')
HASH = re.compile(r'\b[0-9a-fA-F]{16}\b')


def targets():
    groups = defaultdict(set)
    for name, label in [('reads', 'shadow'), ('wave', 'wave32'), ('water', 'water-mask')]:
        with (DOCS / f'genesis-{name}.csv').open() as f:
            for row in csv.DictReader(f):
                groups[row['shader'][:16]].add(label)
    groups['1aa247ed3653b616'].add('water-lighting')
    return groups


def summarize(lines):
    groups = targets()
    total = missed = 0
    sums = defaultdict(float)
    coverage = defaultdict(int)
    peak = defaultdict(float)
    for line in lines:
        match = REPORT.search(re.sub(r'\x1b\[[0-9;]*m', '', line))
        if not match:
            continue
        frames = int(match[1])
        if not frames:
            continue
        total += frames
        if float(match[2]) > 0:
            missed += frames
        seen = set()
        for item in match[3].split('; '):
            if not item:
                continue
            entry = ENTRY.fullmatch(item)
            if not entry:
                raise ValueError(f'Unrecognized timing entry {item!r}')
            name, mean, longest = entry.groups()
            queue = 'compute' if name.endswith(' (compute queue)') else 'graphics'
            key = (queue, name.removesuffix(' (compute queue)'))
            if key not in seen:
                coverage[key] += frames
                seen.add(key)
            sums[key] += frames * float(mean)
            peak[key] = max(peak[key], float(longest))
    if not total or not sums:
        raise ValueError('No usable REZ_CARD_TIMES reports. Enable REZ_CARD_TIMES=1 for a separate profiling run.')
    rows = []
    for key in sorted(sums, key=sums.get, reverse=True):
        queue, name = key
        labels = set()
        for h in HASH.findall(name):
            labels.update(groups.get(h.lower(), ()))
        rows.append((queue, name, '+'.join(sorted(labels)), round(sums[key]/total, 5),
                     round(sums[key]/coverage[key], 5), coverage[key], total, peak[key]))
    return rows, missed


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('log', type=Path)
    args = parser.parse_args()
    with args.log.open(encoding='utf-8-sig', errors='replace') as stream:
        try:
            rows, missed = summarize(stream)
        except ValueError as e:
            parser.error(str(e))
    if missed:
        print(f'Warning: {missed} frames in reports with dropped marks.', file=sys.stderr)
    writer = csv.writer(sys.stdout, lineterminator='\n')
    writer.writerow(('queue', 'pass', 'research', 'reported_ms_per_total_frame',
                     'ms_per_listed_frame', 'listed_frames', 'total_frames', 'longest_stretch_ms'))
    writer.writerows(rows)
