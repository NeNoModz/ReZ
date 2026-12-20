"""Exercise generated CMDs, Windows PowerShell startup and the real Genesis V mode logic without a GPU."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from package_genesis_alpha2 import genesis_controls

ROOT = Path(__file__).resolve().parents[1]
MASKS = dict(baseline=0, copy=1, shadow=2, cache=4, rt=8, alpha1=15, copy2=16, rt2=32,
             new=48, probe=64, matrix=128, hot=192, all=255)
# The stand-in launcher sets two representative launcher inputs and runs the same
# function as PLAY_AMD. The probe uses the production parser and translator.
PROBE = r'''
fn main() {
    use std::{env, process::Command};
    use rez_shader::emit::*;
    if env::args().len() == 1 {
        let status = Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "startup.ps1"])
            .env("REZ_LAUNCHER_SWITCHES", "GPU_VENDOR=AMD;FRAME_GENERATOR=fsr")
            .env("REZ_F10_START", "frame_cap=60")
            .status().unwrap();
        assert!(status.success());
        return;
    }
    set_host_amd(true);
    set_host_rx_9000(0x1002, 0x747e);
    let flag = env::var("REZ_GENESIS_V").unwrap_or_default();
    assert_eq!(env::var("REZ_CARD_TIMES").as_deref(), Ok("1"));
    assert_eq!(env::var("REZ_FRAME_GENERATOR").as_deref(), Ok("fsr"));
    assert!(env::var("REZ_F10_START").unwrap().contains("frame_cap=60"));
    assert!(env::var("REZ_UNKNOWN_CONTROL_TEST").is_err());
    std::fs::write("result.txt", format!("{} {} {}", parse(&flag), shader_opt(), flag)).unwrap();
}
'''
STARTUP = r'''
$ErrorActionPreference = 'Stop'
$root = Join-Path $PSScriptRoot 'versions\v2.4.0-complete.1'
. (Join-Path $root 'scripts\ENV_AMD.ps1')
Set-BogdyEngineEnvironment -Root $root -Cache (Join-Path $root 'cache') -Data (Join-Path $root 'data') | Out-Null
& (Join-Path $root 'rez-engine.exe') probe
exit $LASTEXITCODE
'''


def build_probe():
    # Materialize only in a clean CI working tree. Keep the engine and its lock untouched.
    src = (ROOT / 'crates/rez-gpu/src/genesis_v.rs').read_text(encoding='utf8')
    parser = src[src.index('pub const COPY:'):src.index('pub fn enabled(')]
    example = ROOT / 'crates/rez-shader/examples/genesis_controls.rs'
    example.parent.mkdir(exist_ok=True)
    with example.open('x', encoding='utf8') as f:
        f.write(parser + PROBE)
    try:
        subprocess.run(['cargo', 'build', '--locked', '-p', 'rez-shader', '--features', 'genesis-v',
                        '--example', 'genesis_controls'], cwd=ROOT, check=True)
    finally:
        example.unlink()
    return ROOT / 'target/debug/examples/genesis_controls.exe'


def verify(root, exe, files):
    version = root / 'versions/v2.4.0-complete.1'
    scripts = version / 'scripts'
    scripts.mkdir(parents=True)
    shutil.copyfile(exe, root / 'ReZ-Launcher.exe')
    shutil.copyfile(exe, version / 'rez-engine.exe')
    for name in ('PLAY_AMD.ps1', 'ENV_AMD.ps1'):
        shutil.copyfile(ROOT / 'scripts' / name, scripts / name)
    (root / 'startup.ps1').write_text(STARTUP, encoding='ascii')
    switches = scripts / 'engine-switches.txt'
    old = b'REZ_CARD_TIMES\r\nREZ_CUSTOM_CONTROL'
    switches.write_bytes(old)
    for name, body in files.items():
        # Wait for the child only in the test. Production leaves the GUI open.
        (version / name).write_bytes(body.replace(b'start "" ', b'start "" /wait '))
    result = root / 'result.txt'

    def run(name, success=True):
        result.unlink(missing_ok=True)
        env = dict(os.environ, REZ_GENESIS_V='all', REZ_UNKNOWN_CONTROL_TEST='1')
        p = subprocess.run(['cmd.exe', '/d', '/c', name], cwd=version, env=env,
                           input=b'\r\n', stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60)
        if (p.returncode == 0) != success:
            raise RuntimeError(f'{name} returned {p.returncode}: {p.stdout!r}')
        if not success or name == 'REPAIR_V.cmd':
            assert not result.exists()
            return
        if not result.exists():
            raise RuntimeError(f'{name} did not reach engine probe: {p.stdout!r}')
        bits, opt, value = result.read_text().split(' ')
        print(f'{name}: mode={bits} shader_opt={opt} value={value!r}', flush=True)
        return int(bits), int(opt), value

    # Reproduce the old failure before repairing the same installation.
    new_hot = (version / 'V_HOT.cmd').read_bytes()
    legacy = b''.join(line for line in new_hot.splitlines(keepends=True)
                      if b'GENESIS_V_SETUP.ps1' not in line and b'goto failed' not in line)
    (version / 'legacy.cmd').write_bytes(legacy)
    before = run('legacy.cmd')
    assert before[0] == 0 and before[2] == ''
    run('REPAIR_V.cmd')
    updated = switches.read_bytes()
    assert updated.startswith(old) and updated.splitlines() == old.splitlines() + [b'REZ_GENESIS_V']
    run('REPAIR_V.cmd')
    assert updated == switches.read_bytes()
    assert run('legacy.cmd') == (192, before[1] | (3 << 19), 'hot')
    switches.write_bytes(b'REZ_CUSTOM_CONTROL')
    for mode, bits in MASKS.items():
        expected = '' if not bits else mode
        assert run(f'V_{mode.upper()}.cmd') == (bits, before[1] | ((bits >> 6) << 19), expected)
    assert switches.read_bytes().splitlines() == [b'REZ_CUSTOM_CONTROL', b'REZ_GENESIS_V', b'REZ_CARD_TIMES']
    switches.unlink()
    run('V_HOT.cmd', False)
    switches.write_bytes(b'invalid')
    run('V_HOT.cmd', False)
    assert switches.read_bytes() == b'invalid'
    print('All 13 modes passed. Legacy repair, settings, idempotence and failure paths passed.')


if __name__ == '__main__':
    controls = genesis_controls()
    with tempfile.TemporaryDirectory(prefix='ReZ launcher test ') as tmp:
        verify(Path(tmp), build_probe(), controls)
    out = Path(sys.argv[1])
    out.mkdir()
    for name in ('REPAIR_V.cmd', 'GENESIS_V_SETUP.ps1'):
        (out / name).write_bytes(controls[name])
