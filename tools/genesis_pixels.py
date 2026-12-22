"""AMD RTShadowTrace coordinate experiment, pinned to Genesis I."""
import re

# Primary XY and quad-selected XY only. Skip later unrelated table lookups.
PIXELS = {
    '1250': (283,284,491,490), '2219': (384,385,552,551),
    '22f3': (386,387,554,555), '43ce': (99,143,346,345),
    '534b': (277,278,482,481), '693d': (388,389,567,566),
    '7ec1': (385,386,563,562), '8137': (278,279,486,485),
    '8816': (99,143,349,348), '9701': (248,249,413,414),
    '9ad3': (248,249,416,415), 'a41f': (386,387,558,557),
    'a96b': (245,246,406,405), 'b1e1': (99,143,350,349),
    'c2d3': (245,246,408,407), 'd50c': (249,250,416,415),
    'e9c3': (99,143,352,351), 'f656': (249,250,414,413),
    'fb51': (282,283,490,489), 'ffd9': (391,392,563,562),
}


def pixels(source, filename):
    for number in PIXELS[filename[:4]]:
        name = f'_{number}'
        assert source.count(f'uint {name} = ') == 1
        old = f'float(int({name}))'
        new = f'float({name})'
        assert old in source and new in source
        source = source.replace(old, new)
    return source


def validate_domain():
    """Check every integer in a conservative 21-bit dispatch-derived range."""
    import struct
    signed = struct.Struct('<i')
    unsigned = struct.Struct('<I')
    binary32 = struct.Struct('<f')
    for i in range(1 << 21):
        j = signed.unpack(unsigned.pack(i))[0]
        if binary32.pack(i) != binary32.pack(j):
            raise ValueError(i)


def report(root):
    import csv
    import sys
    from genesis_shadow_metrics import peak_live

    writer = csv.writer(sys.stdout, lineterminator='\n')
    writer.writerow(['shader', 'variant', 'sitofp', 'ssa', 'trace_sites', 'live_at_proceed', 'peak_live'])
    files = sorted((root / 'base/replace-amd').glob('*.ll'))
    assert len(files) == len(PIXELS) and {p.name[:4] for p in files} == PIXELS.keys()
    for p in files:
        for label in ('base', 'pixel', 'both', 'combined'):
            path = root / label / 'replace-amd' / p.name
            s = path.read_text()
            sites = s.count('call void @dx.op.rayQuery_TraceRayInline')
            if label == 'base':
                baseline = sites
            assert sites == baseline and sites > 0
            writer.writerow([p.name, label, s.count(' = sitofp '),
                             len(re.findall(r'^  %\d+ = ', s, re.M)), sites,
                             peak_live(s, traversal=True), peak_live(s)])


if __name__ == '__main__':
    import argparse
    from pathlib import Path
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path)
    args = parser.parse_args()
    validate_domain()
    if args.report:
        report(args.report)
