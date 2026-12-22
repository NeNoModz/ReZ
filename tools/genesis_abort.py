"""Research only. Run python tools/genesis_abort.py --dxc dxc > results.csv.

The host guard breaks at 4095. On fallthrough the same local uint is in
[0,4094], so all three matched console predicates are false, including
after a wrapped increment. Keep the entire console block for uncapped builds.
No counter increments, dynamic limits or reachable Abort calls are edited.
"""
import argparse
import csv
from pathlib import Path
import re
import subprocess
import sys
import tempfile

AMD = Path(__file__).resolve().parents[1] / 'shaders/replace-amd'
SITES = {
    '3592426e3e9142d8': 8, '36f04a4ed0ad1d9b': 4, '3d121c93c7f9a057': 2,
    'a74a0746279f960d': 3, 'aeb93e0888250bd3': 3, 'b58eb3ca6ee46427': 8,
}
GUARDS = re.compile(
    r'(?P<host>^#ifndef AMD_VARIANT_NO_CAND_CAP\n[ \t]*// Host candidate stop[^\n]*\n'
    r'\s*if \((?P<site>site\d+)_count >= 4095u\)\s*\{\s*'
    r'(?P<query>_\d+)\.Abort\(\);\s*break;\s*\}\n)'
    r'#endif\n(?P<console>\s*if \((?:(?P=site)_count > 65534u|'
    r'!\((?P=site)_count < 65535u\)|(?P=site)_count == 4294967295u)\)'
    r'\s*\{\s*(?P=query)\.Abort\(\);\s*(?:(?P=site)_cap = 4294967295u;\s*)?'
    r'break;\s*\}\n)', re.M)


def specialize(source, expected):
    def replace(match):
        if source.count(f"uint {match['site']}_count = 0u;") != 1:
            raise ValueError(match['site'])
        return match['host'] + '#else\n' + match['console'] + '#endif\n'

    result, count = GUARDS.subn(replace, source)
    if count != expected or source.count('#ifndef AMD_VARIANT_NO_CAND_CAP') != expected:
        raise ValueError(f'Expected {expected} guard pairs, matched {count}')
    return result


def measure(dxc, path, uncapped):
    blob, asm = path.with_suffix('.dxil'), path.with_suffix('.ll')
    flags = ['-DAMD_VARIANT_NO_CAND_CAP=1'] if uncapped else []
    subprocess.run([dxc, '-T', 'cs_6_6', '-E', 'main', '-O3', '-Qstrip_reflect',
                    '-I', AMD, *flags, '-Fo', blob, '-Fc', asm, path], check=True)
    ir = asm.read_text()
    calls = re.findall(r'call \w+ @dx\.op\.rayQuery_(\w+)(?:\.\w+)?\(', ir)
    data = blob.read_bytes()
    return data, (len(data), len(re.findall(r'^  %\d+ = ', ir, re.M)),
                  ir.count('  br i1 '), calls.count('Abort'), calls.count('TraceRayInline'),
                  calls.count('Proceed'), calls.count('CommitNonOpaqueTriangleHit'))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dxc', required=True)
    args = parser.parse_args()
    rows = []
    with tempfile.TemporaryDirectory() as tmp:
        for shader, sites in SITES.items():
            name = shader + '.compute.hlsl'
            source = (AMD / name).read_text()
            candidate = specialize(source, sites)
            path = Path(tmp) / name
            for uncapped in (False, True):
                path.write_text(source)
                original, before = measure(args.dxc, path, uncapped)
                path.write_text(candidate)
                modified, after = measure(args.dxc, path, uncapped)
                if uncapped and original != modified:
                    raise ValueError(f'{shader} uncapped binary changed')
                if before[4:] != after[4:] or not all(before[4:]):
                    raise ValueError(f'{shader} traversal mismatch {before} {after}')
                for label, metrics in [('base', before), ('specialized', after)]:
                    rows.append((shader, sites, 'uncapped' if uncapped else 'default',
                                 label, original == modified, *metrics))
    writer = csv.writer(sys.stdout, lineterminator='\n')
    writer.writerow(['shader', 'guard_pairs', 'mode', 'variant', 'pair_identical',
                     'bytes', 'ssa', 'conditional_branches', 'abort', 'trace', 'proceed', 'commit'])
    writer.writerows(rows)


if __name__ == '__main__':
    main()
