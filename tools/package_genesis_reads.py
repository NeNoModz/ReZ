"""Bundle three opt-in AMD trials for the existing REZ trial launcher."""
import argparse
import hashlib
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

from genesis_pixels import PIXELS

ROOT = Path(__file__).resolve().parents[1]


def package(root, output):
    entries = {'TRY_RT_AUDIT.ps1': ROOT / 'scripts/TRY_RT_AUDIT.ps1',
               'README.md': ROOT / 'docs/GENESIS_II_READS.md',
               'genesis-reads.csv': ROOT / 'docs/genesis-reads.csv'}
    for label, variant in [('original', 'base'), ('baseline', 'combined'), ('candidate', 'reads')]:
        paths = sorted((root / variant / 'replace-amd').glob('*.compute.dxil'))
        if len(paths) != 20 or {p.name[:4] for p in paths} != set(PIXELS):
            raise ValueError(f'Incomplete {variant} folder')
        for p in paths:
            if not (ROOT / 'shaders/replace-amd' / p.with_suffix('.hlsl').name).is_file():
                raise ValueError(p)
            if p.read_bytes()[:4] != b'DXBC':
                raise ValueError(p)
            entries[f'{label}/{p.name}'] = p
    hashes = []
    with ZipFile(output, 'x', compression=ZIP_DEFLATED) as archive:
        for name, path in entries.items():
            data = path.read_bytes()
            hashes.append(f'{hashlib.sha256(data).hexdigest()}  {name}\n')
            archive.writestr(name, data)
        archive.writestr('SHA256.txt', ''.join(hashes))
    with ZipFile(output) as archive:
        if archive.testzip() is not None or len(archive.namelist()) != 64:
            raise ValueError('Trial archive failed verification')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    package(args.root, args.output)
