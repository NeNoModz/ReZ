"""Stage a disposable Alpha 2 engine build tree without touching the caller's shaders."""
import argparse
from pathlib import Path
import subprocess
import sys

from build_genesis_ii import ROOT, jobs, sources
from genesis_empty_mask import candidates
from genesis_candidate_half import compact


def prepare(dest):
    if dest.exists():
        raise FileExistsError(dest)
    revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
    subprocess.run(['git', 'clone', '--local', '--no-checkout', '--no-hardlinks',
                    '-c', 'core.autocrlf=false', str(ROOT), str(dest)], check=True)
    subprocess.run(['git', 'checkout', '--detach', revision], cwd=dest, check=True)
    (dest / '.alpha2-stage').touch(exist_ok=False)
    subprocess.run([sys.executable, 'tools/genesis_alpha2.py', 'generate', str(dest.resolve())],
                   cwd=dest, check=True)


def generate(dest):
    if dest.resolve() != ROOT.resolve() or (ROOT / 'target').exists():
        raise ValueError('Expected fresh staging tree')
    # Only the fresh clone created by prepare may be changed.
    (ROOT / '.alpha2-stage').unlink()
    subprocess.run(['git', 'diff', '--exit-code', 'HEAD'], cwd=ROOT, check=True)
    src = sources()
    src.update(candidates(src))
    updates = {name: compact(text) for name, text in src.items()}
    counts = [n for _, n in updates.values() if n]
    if len(counts) != 20 or sum(counts) != 256:
        raise ValueError('Unexpected traversal rounding sites')
    src = {name: text for name, (text, _) in updates.items()}
    variants = [p.with_suffix('.dxil').as_posix() for p, _ in jobs(src)]
    if len(src) != 56 or len(set(variants)) != 76 or len(variants) != 76:
        raise ValueError('Unexpected shader set')
    for name, text in src.items():
        (ROOT / 'shaders/replace-amd' / name).write_bytes(text.encode())
    (ROOT / 'alpha2-expected.txt').write_text('\n'.join(variants), encoding='ascii')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['prepare', 'generate'])
    parser.add_argument('dest', type=Path)
    args = parser.parse_args()
    (prepare if args.action == 'prepare' else generate)(args.dest)
