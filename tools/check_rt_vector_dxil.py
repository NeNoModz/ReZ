"""Compile the isolated position-load candidate and count validated DXIL buffer operations."""
import argparse
import json
from collections import Counter
from pathlib import Path
import re
import subprocess
import check_amd_rt as audit
import rt_vector_loads as vector

p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--dxc', required=True)
p.add_argument('--out', type=Path, required=True)
args = p.parse_args()
args.out.mkdir(parents=True, exist_ok=True)
overlay = args.out / 'source'
subprocess.run(['python', str(Path(vector.__file__)), '--out', str(overlay)], check=True)
rows = {}
for candidate in sorted(overlay.glob('*.hlsl')):
    original = audit.AMD / candidate.name
    variants = {'': []}
    variants.update({folder: [define] for folder, define in audit.VARIANTS.items() if define in original.read_text(encoding='utf-8')})
    for folder, defines in variants.items():
        relative = Path(folder) / candidate.with_suffix('.dxil').name
        row = rows[relative.as_posix()] = {}
        for mode, source in [('scalar', original), ('vector', candidate)]:
            row[mode] = audit.compile_shader(args.dxc, source, args.out, mode, relative, defines)
            asm = (args.out / 'asm' / mode / relative).with_suffix('.asm').read_text(encoding='utf-8')
            calls = Counter(re.findall(r'\bcall\s+[^@\n]*@dx\.op\.(\w+)', asm))
            row[mode]['rawBufferLoad'] = calls['rawBufferLoad']
        for key in ['flags', 'atomicBinOp', 'waveActiveCountBits', 'waveIsFirstLane']:
            assert row['scalar'][key] == row['vector'][key], (relative, key)
        print(relative, 'scalar', row['scalar']['rawBufferLoad'], 'vector', row['vector']['rawBufferLoad'], flush=True)
totals = {mode: {metric: sum(row[mode][metric] for row in rows.values()) for metric in ['rawBufferLoad','bytes']} for mode in ['scalar','vector']}
report = {'totals': totals, 'files': rows, 'note': 'Static compiled instruction counts, not AMD ISA timing or native FPS.'}
(args.out / 'summary.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
print(json.dumps(totals, indent=2))
