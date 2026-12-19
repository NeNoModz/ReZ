"""Smoke-test the bundled PowerShell installer in a disposable version tree."""
import argparse
from hashlib import sha256
from pathlib import Path
import subprocess
import tempfile
from zipfile import ZipFile


def test_install(package, engine_zip, pwsh):
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        trial = root / 'v2.4.0-genesis.2.alpha.1'
        original = root / 'v2.4.0-genesis.1'
        original.mkdir()
        bundle = root / 'trial files'
        with ZipFile(package) as z:
            z.extractall(bundle)
        with ZipFile(engine_zip) as z:
            z.extract('rez-engine.exe', original)
        files = sorted(bundle.rglob('*.dxil'))
        assert len(files) == 76
        for f in files:
            dest = original / f.relative_to(bundle)
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(b'original')
        (original / 'settings.ini').write_text('keep')
        cmd = [pwsh, '-NoProfile', '-File', bundle / 'INSTALL_GENESIS_II.ps1', '-GenesisFolder', original]

        def run(success, expected=''):
            result = subprocess.run(cmd, capture_output=True, text=True)
            assert (result.returncode == 0) == success and expected in result.stderr, result
            assert all((original / f.relative_to(bundle)).read_bytes() == b'original' for f in files)

        data = files[0].read_bytes()
        files[0].write_bytes(b'broken')
        run(False, 'Failed checksum')
        assert not trial.exists()
        files[0].write_bytes(data)
        run(True)
        assert (trial / 'settings.ini').read_text() == 'keep'
        assert all((trial / f.relative_to(bundle)).read_bytes() == f.read_bytes() for f in files)
        assert sha256((trial / 'rez-engine.exe').read_bytes()).digest() == sha256((original / 'rez-engine.exe').read_bytes()).digest()
        run(False, 'Will not overwrite')
        print('Passed checksum rejection, side-by-side copy, preservation and overwrite refusal')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('package')
    parser.add_argument('engine_zip')
    parser.add_argument('--pwsh', default='pwsh')
    args = parser.parse_args()
    test_install(args.package, args.engine_zip, args.pwsh)
