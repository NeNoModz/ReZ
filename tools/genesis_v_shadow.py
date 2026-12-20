"""Generate only inside a disposable stage. Keep every logical 64-lane boundary."""
from pathlib import Path
import sys

NAME = '191ecaed66eea3b1.compute.hlsl'


def rewrite(src):
    def once(old, new):
        nonlocal src
        if src.count(old) != 1:
            raise ValueError(old)
        src = src.replace(old, new)
    once('\n[numthreads(256, 1, 1)]', '\n[WaveSize(32)]\n[numthreads(256, 1, 1)]')
    # All lanes use the same tile address. The tile flag write is after both exchanges.
    once('uint tile = typed_rw_x(e_0_780, view_dword(w1, 0u) + group);',
         'uint tile = 0u;\n        if (WaveIsFirstLane()) tile = typed_rw_x(e_0_780, view_dword(w1, 0u) + group);\n        tile = WaveReadLaneFirst(tile);')
    for i in range(2):
        # Coalesce positive writers only when every physical lane maps to the same word.
        # Mixed waves retain per-thread writes. Neither path assumes a lane layout.
        once(f'if (live && vcc) wave_flags[{i}u', f'''bool same{i} = WaveActiveAllEqual(gi >> 6u);
    bool hit{i} = WaveActiveAnyTrue(live && vcc);
    if (same{i} ? (hit{i} && WaveIsFirstLane()) : (live && vcc)) wave_flags[{i}u''')
    return src


if __name__ == '__main__':
    root = Path(sys.argv[1])
    if not (root / '.alpha2-stage').is_file():
        raise SystemExit('Expected disposable Alpha 2 stage')
    path = root / 'shaders/replace-amd' / NAME
    path.write_text(rewrite(path.read_text(encoding='utf8')), encoding='utf8', newline='\n')
