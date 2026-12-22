"""Package the verified Alpha 2 engine and shader replacements for a side-by-side test."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import zipfile


def genesis_controls(alpha3=False):
    files = {}
    for name in ("GENESIS_V_SETUP.ps1", "REPAIR_V.cmd"):
        source = Path(__file__).parent / "genesis-v-controls" / name
        files[name] = source.read_text(encoding="ascii").replace("\n", "\r\n").encode("ascii")
    modes = ("baseline", "all", "copy", "cache", "shadow", "rt", "alpha1", "new", "copy2", "rt2", "probe", "matrix", "hot")
    if alpha3:
        modes += ("copytrace", "rtstats")
    for mode in modes:
        setting = "" if mode == "baseline" else mode
        lines = ["@echo off", "setlocal EnableExtensions DisableDelayedExpansion",
                 'cd /d "%~dp0" || exit /b 1',
                 'if not exist "rez-engine.exe" goto missing',
                 'if not exist "..\\..\\ReZ-Launcher.exe" goto missing',
                 'set "REZ_CARD_TIMES=1"', f'set "REZ_GENESIS_V={setting}"',
                 r'"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0GENESIS_V_SETUP.ps1"',
                 'if errorlevel 1 goto failed',
                 'cd /d "..\\.." || exit /b 1', 'start "" "ReZ-Launcher.exe"', 'exit /b',
                 ':missing', 'echo Extract inside the copied launcher versions folder beside rez-engine.exe.',
                 ':failed', 'pause', 'exit /b 1', '']
        files["V_" + mode.upper() + ".cmd"] = "\r\n".join(lines).encode("ascii")
    return files


def package(artifact, expected, output, genesis_v=None, alpha3=False):
    variants = expected.read_text(encoding="ascii").splitlines()
    if len(variants) != 76 or len(set(variants)) != 76:
        raise ValueError("Expected 76 unique shader paths")
    if any(not re.fullmatch(r"(?:rt-uncapped/)?[0-9a-f]{16}\.compute\.dxil", name)
           for name in variants):
        raise ValueError("Unexpected shader path")
    if sum(name.startswith("rt-uncapped/") for name in variants) != 20:
        raise ValueError("Expected 20 uncapped variants")
    engine = (artifact / "rez-engine.exe").read_bytes()
    info = (artifact / "build-info.json").read_bytes()
    digest = hashlib.sha256(engine).hexdigest()
    if not engine.startswith(b"MZ") or json.loads(info.decode("utf-8-sig"))["sha256"].lower() != digest:
        raise ValueError("Engine hash or executable header mismatch")
    files = {"rez-engine.exe": engine, "build-info.json": info}
    for name in variants:
        path = PurePosixPath("shader-replace-amd", name)
        data = (artifact / path).read_bytes()
        if len(data) < 32 or data[:4] != b"DXBC" or int.from_bytes(data[24:28], "little") != len(data):
            raise ValueError(f"Invalid shader container {name}")
        files[path.as_posix()] = data
    if genesis_v is not None:
        shadow = "191ecaed66eea3b1.compute.dxil"
        data = (genesis_v / shadow).read_bytes()
        if len(data) < 32 or data[:4] != b"DXBC" or int.from_bytes(data[24:28], "little") != len(data):
            raise ValueError("Invalid shadow container")
        if data == (artifact / "shader-replace-amd" / shadow).read_bytes():
            raise ValueError("Shadow variant identical to baseline")
        files["shader-replace-amd/genesis-v/" + shadow] = data
        exporter = "rez-hot-shader-export.exe"
        files["ShaderTools/" + exporter] = (genesis_v / exporter).read_bytes()
        if not files["ShaderTools/" + exporter].startswith(b"MZ"):
            raise ValueError("Invalid exporter")
        for name in ("EXPORT_HOT_SHADERS.cmd", "EXPORT_HOT_SHADERS.ps1", "README.txt"):
            files["ShaderTools/" + name] = (Path(__file__).parent / "hot-shader-export" / name).read_bytes()
        files.update(genesis_controls(alpha3))
        files["GENESIS_V.txt"] = (Path(__file__).resolve().parents[1] / "docs/GENESIS_V_HANDOFF.md").read_bytes()
    manifest = "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n"
                       for name, data in sorted(files.items()))
    files["SHA256SUMS.txt"] = manifest.encode("ascii")
    with zipfile.ZipFile(output, "x", compression=zipfile.ZIP_DEFLATED) as archive:
        for name, data in sorted(files.items()):
            archive.writestr(zipfile.ZipInfo(name), data, compress_type=zipfile.ZIP_DEFLATED)
    with zipfile.ZipFile(output) as archive:
        if archive.testzip() or set(archive.namelist()) != set(files):
            raise ValueError("Archive verification failed")
        for name, data in files.items():
            if archive.read(name) != data:
                raise ValueError(f"Archive mismatch for {name}")
    print(f"{hashlib.sha256(output.read_bytes()).hexdigest()}  {output.name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifact", type=Path)
    parser.add_argument("expected", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--genesis-v", type=Path)
    parser.add_argument("--alpha3", action="store_true")
    args = parser.parse_args()
    package(args.artifact, args.expected, args.output, args.genesis_v, args.alpha3)
