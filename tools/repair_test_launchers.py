"""Repair only launcher files in the existing combined package; keep engine/shaders exact."""
import argparse
import hashlib
import json
from pathlib import Path
import zipfile
from package_combined_audit import MODES, ROOT, test_command


def digest(data):
    return hashlib.sha256(data).hexdigest()


def archive(path, files):
    with zipfile.ZipFile(path, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as out:
        for name, data in sorted(files.items()):
            out.writestr(name, data)
    path.with_suffix('.zip.sha256').write_text(digest(path.read_bytes())+'  '+path.name+'\n', encoding='ascii')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--original', required=True, type=Path)
    p.add_argument('--out', required=True, type=Path)
    p.add_argument('--settings-helper', required=True, type=Path)
    args = p.parse_args()
    assert digest(args.original.read_bytes()) == '6932ad97864f6981f2142543e0a4ecd3acdafc26940ba70838c1c68a9a7f9c59'
    with zipfile.ZipFile(args.original) as z:
        assert z.testzip() is None
        files = {name: z.read(name) for name in z.namelist()}
    manifest = json.loads(files['perf-tests/manifest.json'])
    for f in manifest['files']:
        assert digest(files[f['path']]) == f['sha256']
    before = dict(files)
    patch = {name: test_command(mode) for name, mode in MODES.items()}
    for name in ['START_TEST.ps1', 'BOOTSTRAP.ps1']:
        patch['perf-tests/'+name] = (ROOT / 'scripts/perf-tests' / name).read_bytes()
    helper=args.settings_helper.read_bytes()
    assert helper[:2] == b'MZ', 'Expected the compiled Windows settings bridge'
    patch['perf-tests/rez-test-settings.exe'] = helper
    patch['READ_ME_FIRST.md'] = (ROOT / 'docs/COMBINED_TEST_GUIDE.md').read_bytes()
    files.update(patch)
    manifest['files'] = [{'path': name, 'sha256': digest(data)} for name, data in sorted(files.items())
                         if name not in ['perf-tests/manifest.json', 'READ_ME_FIRST.md']]
    patch['perf-tests/manifest.json'] = (json.dumps(manifest, indent=2)+'\n').encode()
    files.update(patch)
    for name in before:
        if name == 'rez-engine.exe' or name.endswith('.dxil'):
            assert before[name] == files[name], name
    assert all(name in patch or before[name] == files[name] for name in before)
    args.out.mkdir(parents=True, exist_ok=False)
    archive(args.out / 'REZ-Test-Launcher-Fix.zip', patch)
    archive(args.out / 'REZ-Combined-Native-FPS-Test-Update.zip', files)
    report = {'engineSha256': manifest['engineSha256'], 'engineAndShadersUnchanged': True,
              'manifestFiles': len(manifest['files']), 'patchFiles': sorted(patch)}
    (args.out / 'repair-proof.json').write_text(json.dumps(report, indent=2)+'\n')
    print('LAUNCHER_REPAIR_OK '+json.dumps(report), flush=True)


if __name__ == '__main__':
    main()
