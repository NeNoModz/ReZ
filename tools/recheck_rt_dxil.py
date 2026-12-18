"""Re-inspect already validated DXIL blobs with corrected opcode accounting; never recompile or alter them."""
import argparse
import json
from collections import Counter
from pathlib import Path
import subprocess
import tempfile
import check_amd_rt as audit

p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--dxc', required=True)
p.add_argument('--out', type=Path, required=True)
a = p.parse_args()
audit.check_counter_parser()
previous = json.loads((a.out / 'summary.json').read_text(encoding='utf-8'))
rows = {}
with tempfile.TemporaryDirectory() as tmp:
    asm = Path(tmp) / 'shader.asm'
    for relative, old in previous['files'].items():
        row = rows[relative] = {}
        for mode, expected in old.items():
            blob = a.out / mode / relative
            run = subprocess.run([a.dxc, '-dumpbin', str(blob)], capture_output=True, check=True)
            asm.write_bytes(run.stdout)
            row[mode] = audit.inspect_dxil(blob, asm)
            assert row[mode]['sha256'] == expected['sha256'], (relative, mode, 'blob changed')
        audit.compare(row, 'diagnostics' in row)
        print(relative, 'verified', flush=True)
totals = {}
for mode in ['original','baseline','candidate','diagnostics']:
    group = [row[mode] for row in rows.values() if mode in row]
    if group:
        operations = Counter()
        for row in group:
            operations.update(row['counterOperations'])
        totals[mode] = {'files':len(group), **{k:sum(row[k] for row in group) for k in audit.METRICS}, 'counterOperations':dict(operations)}
for key in ['atomicBinOp','waveActiveCountBits','waveIsFirstLane']:
    assert totals['baseline'][key] < totals['original'][key], key
report = {'reference':previous['reference'], 'totals':totals, 'errors':[], 'files':rows,
          'note':'Re-inspected original validated DXIL blobs; every hash matched the first compile. No shader recompilation.'}
(a.out / 'summary.json').write_text(json.dumps(report, indent=2)+'\n',encoding='utf-8')
print(json.dumps(totals, indent=2))
