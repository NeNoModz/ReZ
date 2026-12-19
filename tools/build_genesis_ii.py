"""Build a version-local AMD shader overlay for Genesis II Alpha 1."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import csv
import hashlib
from pathlib import Path
import subprocess
import tempfile
import zipfile

from build_genesis_shadow import halves, loads
from check_genesis_shadow import check, sample_math
from genesis_lighting import NAME, candidate
from genesis_pixels import PIXELS, pixels, validate_domain
from genesis_reads import AMD, ROOT, vectorize
from genesis_water import SHADERS, packed, check_columns
from genesis_wave import simplify, check as check_votes

VARIANTS = {'rt-uncapped': 'AMD_VARIANT_NO_CAND_CAP',
            'shadow-merge': 'AMD_VARIANT_SHADOW_TILE_MERGE'}


def sources():
    if not __debug__:
        raise RuntimeError('Validation requires Python assertions')
    subprocess.run(['git', 'diff', '--exit-code', '5e8c5d538fc3ee55f5f28a5e73653e9aa061f55b4464e98e61d72a7d031dfaab',
                    '--', 'shaders/replace-amd'], cwd=ROOT, check=True)
    check_votes()
    validate_domain()
    check_columns()
    with (ROOT / 'docs/genesis-wave.csv').open() as f:
        rows = list(csv.DictReader(f))
    ranks = {r['shader']: int(r['ssa']) for r in rows if r['variant'] == 'base'}
    waves = {r['shader'] for r in rows if r['variant'] == 'wave' and int(r['ssa']) < ranks[r['shader']]}
    if len(waves) != 53:
        raise ValueError('Unexpected Wave32 selection')
    out = {}
    for name in sorted(waves | set(SHADERS) | {NAME}):
        path = AMD / name
        s = path.read_text(encoding='utf-8')
        if name in SHADERS:
            t = packed(s)
        elif name == NAME:
            t = candidate(s)
        else:
            t = s
            if name[:4] in PIXELS:
                check(path)
                t = pixels(loads(halves(sample_math(s))), name)
                t, counts = vectorize(t)
                if not counts:
                    raise ValueError(name)
            t = simplify(t)
        if s == t:
            raise ValueError(f'Unchanged source {name}')
        out[name] = t
    return out


def jobs(src):
    for name, text in src.items():
        yield Path(name), None
        for folder, define in VARIANTS.items():
            if define in text:
                yield Path(folder) / name, define


def build(directory, dxc, dxv, *, src=None):
    if src is None:
        src = sources()
    for name, text in src.items():
        (directory / name).write_text(text, encoding='utf-8')

    def compile_shader(job):
        rel, define = job
        target = (directory / 'shader-replace-amd' / rel).with_suffix('.dxil')
        target.parent.mkdir(parents=True, exist_ok=True)
        command = [dxc, '-T', 'cs_6_6', '-E', 'main', '-HV', '2021', '-O3',
                   '-Qstrip_reflect', '-I', AMD, '-Fo', target, '-Fc', target.with_suffix('.ll')]
        if define:
            command += ['-D', define + '=1']
        subprocess.run([*command, directory / rel.name], check=True)
        subprocess.run([dxv, target], check=True, stdout=subprocess.PIPE)
        return target

    with ThreadPoolExecutor(2) as pool:
        return list(pool.map(compile_shader, jobs(src)))


def package(directory, files, dest):
    if len(files) != 76 or len(set(files)) != 76:
        raise ValueError('Unexpected Alpha 1 shader set')
    entries = {p.relative_to(directory).as_posix(): p.read_bytes() for p in files}
    manifest = ''.join(f'{hashlib.sha256(data).hexdigest()}  {name}\n'
                       for name, data in sorted(entries.items()))
    entries['SHADERS.sha256'] = manifest.encode()
    for name in ('scripts/INSTALL_GENESIS_II.ps1', 'docs/GENESIS_II_ALPHA_1.md', 'LICENSE', 'NOTICE.md'):
        entries[Path(name).name] = (ROOT / name).read_bytes()
    with zipfile.ZipFile(dest, 'x') as z:
        for name, data in sorted(entries.items()):
            z.writestr(zipfile.ZipInfo(name), data, compress_type=zipfile.ZIP_DEFLATED)
    with zipfile.ZipFile(dest) as z:
        if z.testzip() or set(z.namelist()) != set(entries):
            raise ValueError('Bad trial archive')
    print(hashlib.sha256(dest.read_bytes()).hexdigest(), dest.name)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    parser.add_argument('--dxc', default='dxc')
    parser.add_argument('--dxv', default='dxv')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        package(root, build(root, args.dxc, args.dxv), args.output)
