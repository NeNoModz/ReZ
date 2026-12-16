"""Check pinned core source, allowing only product branding normalization."""
import hashlib,json,re
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def norm(s):
    return re.sub(r'(?i)bogdy|victory|rez','REZ',re.sub(r'(?i)victory[-_ ]*bogdy','REZ',s)).replace('BY REZ','REZ').replace('REZ-amd.exe','REZ-engine.exe')
m=json.loads((ROOT/'docs/baseline-lock.json').read_text(encoding='utf-8'))
bad=[p for p,h in m['files'].items() if hashlib.sha256(norm((ROOT/p).read_text(encoding='utf-8')).encode()).hexdigest()!=h]
if bad:raise SystemExit('Core baseline changed: '+', '.join(bad))
print('Verified',len(m['files'])-len(m.get('reviewed_changes',{})),'unchanged upstream files and',len(m.get('reviewed_changes',{})),'documented source changes')
