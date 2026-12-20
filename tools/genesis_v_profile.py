"""Compare profiled Genesis logs over user-selected UTC windows. No raw frames or lows inferred."""
import argparse
from collections import Counter
import datetime
import json
import re
from statistics import mean

ANSI = re.compile(r'\x1b\[[0-9;]*m')
FPS = re.compile(r'XeSS frame generation: ([\d.]+) presents a second, ([\d.]+) pictures shown; .*? (\d+) over 50 ms, (\d+) over 100 ms')
GPU = re.compile(r"the card's time by what ran .*?per frame over (\d+) frames: graphics queue ([\d.]+) ms.*? ([\d.]+) marks not taken")
HOST = re.compile(r'rez_gpu::host: ([\d.]+) fps,')
LABELS = {
    'list_gaps': 'between lists',
    'behind_copy': 'between lists: a submission sent and not begun, behind a wait for the copy queue',
    'after_present': "between lists: a list the queue had and not begun, after layer: the present's copy",
    'shadow': 'compute 191ecaed66eea3b1',
    'compute_39f0': 'compute 39f0e9aeb156a61c',
    'structures': 'layer: ray-tracing structure builds',
    'xess': 'layer: upscaler (XeSS)',
}


def summarize(lines, start=None, end=None):
    weight, total, counters = Counter(), Counter(), Counter()
    copy_total, copy_frames = Counter(), Counter()
    fps, host = [], []
    modes = set()
    for raw in lines:
        line = ANSI.sub('', raw)
        if mode := re.search(r'Genesis V alpha ([12](?:\.\d+)?) requested (.+)', line):
            modes.add(f'alpha {mode[1]} {mode[2].strip()}')
        if not re.match(r'^\d{4}-\d\d-\d\dT', line):
            continue
        stamp = datetime.datetime.fromisoformat(line[:19])
        if (start and stamp < start) or (end and stamp >= end):
            continue
        if match := FPS.search(line):
            fps.append(tuple(map(float, match.groups())))
        if match := HOST.search(line):
            host.append(float(match[1]))
        if 'Genesis V 150 frames ' in line:
            counters.update({k: int(v) for k, v in re.findall(r'(\w+)=(\d+)', line)})
        if copy := re.search(r'Genesis V copy2 queue=(\d+) frames=(\d+) gaps=(\d+) (.+)', line):
            queue, frames = copy[1], int(copy[2])
            if frames:
                for key, ms in re.findall(r'(\w+_ms)=([\d.]+)', copy[4]):
                    field = f'queue_{queue}_{key}'
                    copy_total[field] += frames * float(ms)
                    copy_frames[field] += frames
        if match := GPU.search(line):
            n = int(match[1])
            if not n:
                continue
            if float(match[3]):
                raise ValueError('GPU timestamp buffer overflow, choose a complete window')
            total['graphics'] += float(match[2]) * n
            weight['graphics'] += n
            for key, label in LABELS.items():
                if sample := re.search(r'(?:\): |; )' + re.escape(label) + r' ([\d.]+) \(', line):
                    total[key] += n * float(sample[1])
                    weight[key] += n
    if not weight or not (fps or host):
        raise ValueError('No paired FPS and REZ_CARD_TIMES samples in the selected window')
    if len(modes) > 1:
        raise ValueError('Do not mix different switch sets in a log')
    out = dict(requested=next(iter(modes), 'unreported'), intervals=len(fps or host),
               source='XeSS presents' if fps else 'host', counters=dict(counters),
               rendered_fps=round(mean(x[0] for x in fps) if fps else mean(host), 4),
               gpu_ms={k: round(total[k]/weight[k], 4) for k in weight}, sampled_frames=dict(weight))
    if copy_frames:
        out['copy_ms_per_frame'] = {k: round(copy_total[k]/copy_frames[k], 4) for k in copy_frames}
        out['copy_sampled_frames'] = dict(copy_frames)
    if fps:
        out.update(shown_fps=round(mean(x[1] for x in fps), 4),
                   over_50_ms=int(sum(x[2] for x in fps)), over_100_ms=int(sum(x[3] for x in fps)))
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('logs', nargs='+', type=argparse.FileType('r', encoding='utf-8-sig'))
    parser.add_argument('--start', action='append', type=datetime.datetime.fromisoformat,
                        help='UTC YYYY-MM-DDTHH:MM:SS without Z, once per log, inclusive')
    parser.add_argument('--end', action='append', type=datetime.datetime.fromisoformat,
                        help='UTC YYYY-MM-DDTHH:MM:SS without Z, once per log, exclusive')
    args = parser.parse_args()
    for times in (args.start, args.end):
        if times and (len(times) != len(args.logs) or any(t.tzinfo for t in times)):
            parser.error('Supply one UTC timestamp without timezone per log for each option used')
    reports = [summarize(log, args.start and args.start[i], args.end and args.end[i])
               for i, log in enumerate(args.logs)]
    if len({r['source'] for r in reports}) > 1:
        parser.error('Cannot compare different FPS sources')
    print(json.dumps({'runs': reports, 'rendered_fps_delta_vs_first':
                      [round(r['rendered_fps']-reports[0]['rendered_fps'], 4) for r in reports[1:]],
                      'notes': 'Intervals selected by report timestamp. Gaps overlap. Missing top-list entries are excluded. Verify matched settings, duration and route.'}, indent=2))


if __name__ == '__main__':
    main()
