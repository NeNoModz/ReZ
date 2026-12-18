"""Build a minimal AMD test update from the optimized engine and audited overlays."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import zipfile

import check_amd_rt as audit

ROOT = Path(__file__).resolve().parents[1]
MODES = {
    'TEST_0_CORE_ONLY.cmd': 'core',
    'TEST_1_PACKED_RT.cmd': 'packed',
    'TEST_2_FUSED_COPY.cmd': 'fused',
    'TEST_3_TRIANGLES.cmd': 'triangle',
    'TEST_4_VECTOR_LOADS.cmd': 'vector',
    'TEST_5_PROBE_BINS.cmd': 'probes',
    'TEST_6_ALL.cmd': 'all',
}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def test_command(mode):
    return ('@echo off\r\nsetlocal EnableExtensions DisableDelayedExpansion\r\n'
            f'"%SystemRoot%\\System32\\WindowsPowerShell\\v1.0\\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0perf-tests\\BOOTSTRAP.ps1" -Mode {mode}\r\n'
            'if errorlevel 1 pause\r\n').encode('ascii')


def run(*args):
    subprocess.run([sys.executable, *map(str, args)], cwd=ROOT, check=True)


def copy_dxil(source, destination):
    files = list(source.rglob('*.dxil'))
    if not files:
        raise ValueError(f'No compiled shaders in {source}')
    for file in files:
        to = destination / file.relative_to(source)
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(file, to)
    return len(files)


def triangle_flags(flags):
    expected = Counter()
    for value, n in flags.items():
        expected[str(int(value) | 0x200)] += n
    return dict(expected)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--engine', required=True, type=Path)
    p.add_argument('--engine-commit', required=True)
    p.add_argument('--dxc', required=True)
    p.add_argument('--settings-helper', required=True, type=Path)
    p.add_argument('--out', required=True, type=Path)
    args = p.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    work = args.out / 'checks'
    package = args.out / 'update'
    package.mkdir()
    binaries = list(args.engine.rglob('rez-engine.exe'))
    if len(binaries) != 1:
        raise ValueError(f'Expected one built engine, found {len(binaries)}')
    built = binaries[0].parent
    info = json.loads((built / 'build-info.json').read_text(encoding='utf-8-sig'))
    if info['dirty'] or info['cpuTarget'] != 'x86-64-v3' or info['profile'] != 'amd':
        raise ValueError('Expected a clean optimized AMD engine build')
    if not args.engine_commit.startswith(info['commit']) or info['sha256'] != sha(binaries[0]):
        raise ValueError('Engine source revision or executable checksum mismatch')
    for name in ['rez-engine.exe', 'build-info.json']:
        shutil.copy2(built / name, package / name)
    # Ship the matching AMD set only; retain the installed non-AMD/runtime files.
    shutil.copytree(built / 'shader-replace-amd', package / 'shader-replace-amd')
    run(ROOT / 'tools/check_amd_rt.py', '--dxc', args.dxc, '--out', work / 'rt')
    run(ROOT / 'tools/check_rt_vector_dxil.py', '--dxc', args.dxc, '--out', work / 'vector')
    run(ROOT / 'tools/rt_probe_bins.py', '--dxc', args.dxc, '--out', work / 'probes')
    overlays = package / 'perf-tests/overlays'
    counts = {}
    for mode, source in [('triangle', work / 'rt/candidate'), ('vector', work / 'vector/vector'), ('probes', work / 'probes/probes')]:
        counts[mode] = copy_dxil(source, overlays / mode)
    all_folder = overlays / 'all'
    copy_dxil(overlays / 'triangle', all_folder)
    # Compose overlapping triangle specialization with the two other shader
    # transforms instead of overwriting them with a triangle-disabled binary.
    combined = {}
    for kind, folder in [('vector', work / 'vector/source'), ('probes', work / 'probes/source')]:
        report = json.loads((work / kind / 'summary.json').read_text())
        for file in sorted(folder.glob('*.hlsl')):
            original = audit.AMD / file.name
            variants = {'': []}
            variants.update({name: [define] for name, define in audit.VARIANTS.items()
                             if define in original.read_text(encoding='utf-8')})
            for variant, defines in variants.items():
                relative = Path(variant) / file.with_suffix('.dxil').name
                record = audit.compile_shader(args.dxc, file, work, 'combined', relative,
                                              defines + ['REZ_RT_TRIANGLE_ONLY'])
                baseline = report['files'][relative.as_posix()]['vector' if kind == 'vector' else 'probes']
                assert record['flags'] == triangle_flags(baseline['flags']), (relative, 'flags')
                for key in ['allocations', 'atomicBinOp', 'waveActiveCountBits', 'waveIsFirstLane']:
                    assert record[key] == baseline[key], (relative, key)
                combined[relative.as_posix()] = record
    copy_dxil(work / 'combined', all_folder)
    counts['all'] = len(list(all_folder.rglob('*.dxil')))
    tests = package / 'perf-tests'
    shutil.copy2(ROOT / 'scripts/perf-tests/START_TEST.ps1', tests / 'START_TEST.ps1')
    shutil.copy2(ROOT / 'scripts/perf-tests/BOOTSTRAP.ps1', tests / 'BOOTSTRAP.ps1')
    shutil.copy2(args.settings_helper, tests / 'rez-test-settings.exe')
    shutil.copy2(ROOT / 'docs/COMBINED_TEST_GUIDE.md', package / 'READ_ME_FIRST.md')
    for name in ['LICENSE', 'NOTICE.md']:
        shutil.copy2(ROOT / name, tests / name)
    for name, mode in MODES.items():
        (package / name).write_bytes(test_command(mode))
    files = []
    for file in sorted(package.rglob('*')):
        if file.is_file() and file.name != 'READ_ME_FIRST.md':
            files.append({'path': file.relative_to(package).as_posix(), 'sha256': sha(file)})
    manifest = {'engineCommit': args.engine_commit, 'engineSha256': info['sha256'],
                'scope': 'All native-FPS audit changes; five optional experiments',
                'overlayFiles': counts, 'files': files}
    (tests / 'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n', encoding='utf-8')
    (args.out / 'combined-proof.json').write_text(json.dumps(combined, indent=2)+'\n', encoding='utf-8')
    # Validation before the archive is made; no game or installed package required.
    subprocess.run(['pwsh', '-NoProfile', '-File', str(tests / 'START_TEST.ps1'), '-ValidateOnly'], check=True)
    output = args.out / 'REZ-Combined-Native-FPS-Test-Update.zip'
    with zipfile.ZipFile(output, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for file in sorted(package.rglob('*')):
            if file.is_file():
                z.write(file, file.relative_to(package).as_posix())
    output.with_suffix('.zip.sha256').write_text(f'{sha(output)}  {output.name}\n', encoding='ascii')
    print(f'COMBINED_UPDATE_OK bytes={output.stat().st_size} overlays={counts} engine={info["sha256"]}', flush=True)


if __name__ == '__main__':
    main()
