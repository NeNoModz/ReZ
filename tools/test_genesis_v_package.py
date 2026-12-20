"""Exercise the overlay against fixture binaries, including the launcher switches."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

from package_genesis_alpha2 import genesis_controls, package


class Package(unittest.TestCase):
    def test_alpha3_adds_only_diagnostic_controls(self):
        baseline = genesis_controls()
        alpha3 = genesis_controls(alpha3=True)
        self.assertEqual(set(alpha3) - set(baseline), {'V_COPYTRACE.cmd', 'V_RTSTATS.cmd'})
        for name, body in baseline.items():
            self.assertEqual(alpha3[name], body)
        for mode in ('copytrace', 'rtstats'):
            self.assertIn(f'set "REZ_GENESIS_V={mode}"'.encode(), alpha3[f'V_{mode.upper()}.cmd'])

    def test_controls(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            shaders = root / 'shader-replace-amd'
            (shaders / 'rt-uncapped').mkdir(parents=True)
            variants = [f'{i:016x}.compute.dxil' for i in range(56)]
            variants.extend('rt-uncapped/' + name for name in variants[:20])
            expected = root / 'expected'
            expected.write_text('\n'.join(variants), encoding='ascii')
            shadow = '191ecaed66eea3b1.compute.dxil'
            header = b'DXBC' + bytes(20) + (32).to_bytes(4, 'little')
            for name in variants + [shadow]:
                (shaders / name).write_bytes(header + b'base')
            (root / shadow).write_bytes(header + b'test')
            for name in ('rez-engine.exe', 'rez-hot-shader-export.exe'):
                (root / name).write_bytes(b'MZfixture')
            (root / 'build-info.json').write_text(json.dumps({'sha256': hashlib.sha256(b'MZfixture').hexdigest()}))
            output = root / 'overlay.zip'
            package(root, expected, output, root)
            with zipfile.ZipFile(output) as archive:
                for mode in ('baseline', 'alpha1', 'new', 'all', 'copy2', 'rt2', 'probe', 'matrix', 'hot', 'copy', 'cache', 'rt', 'shadow'):
                    cmd = archive.read(f'V_{mode.upper()}.cmd').decode('ascii')
                    value = '' if mode == 'baseline' else mode
                    self.assertIn(f'set "REZ_GENESIS_V={value}"', cmd)
                    self.assertIn('set "REZ_CARD_TIMES=1"', cmd)
                    self.assertLess(cmd.index('GENESIS_V_SETUP.ps1'), cmd.index('if errorlevel 1 goto failed'))
                    self.assertLess(cmd.index('if errorlevel 1 goto failed'), cmd.index('start ""'))
                    self.assertIn('start "" "ReZ-Launcher.exe"', cmd)
                self.assertIn('GENESIS_V_SETUP.ps1', archive.namelist())
                self.assertIn('REPAIR_V.cmd', archive.namelist())
                accepted = (Path(__file__).resolve().parents[1] / 'scripts/engine-switches.txt').read_text().splitlines()
                self.assertTrue({'REZ_CARD_TIMES', 'REZ_GENESIS_V'} <= set(accepted))
                self.assertNotIn('shader-replace-amd/' + shadow, archive.namelist())
                self.assertIn('shader-replace-amd/genesis-v/' + shadow, archive.namelist())
                self.assertIn('ShaderTools/EXPORT_HOT_SHADERS.cmd', archive.namelist())
