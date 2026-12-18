"""Run with python tools/bench_copy_spans.py and rustc 1.88+ on PATH.

Extract the production fallback sweep and compare with and without its
disjoint-group shortcut. No Windows SDK, Cargo packages or GPU required.
"""
from pathlib import Path
import os
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / 'crates/rez-gpu/src'


def source():
    host = (SRC / 'host.rs').read_text(encoding='utf-8')
    begin = host.index('struct CopySpan {')
    end = host.index('\n}', host.index('fn copy_spans(', begin)) + 2
    code = host[begin:end]
    guard = 'if copy_spans_fast::append_disjoint(buffer, &mut spans) { continue; }'
    code = re.sub(r'if copy_spans_fast::append_disjoint\(buffer, &mut spans\)\s*\{\s*continue;\s*\}', '', code)
    marker = 'for buffer in starts.chunk_by(|a, b| a.0 == b.0) {'
    if code.count(marker) != 1 or 'append_disjoint' in code:
        raise ValueError('Review changed production sweep before comparing')
    helper = (SRC / 'host/copy_spans_fast.rs').read_text(encoding='utf-8')
    original = code[code.index('fn copy_spans('):].replace('fn copy_spans(', 'fn baseline(', 1)
    return ('#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n' + code.replace(marker, marker + guard)
            + '\nmod copy_spans_fast {\n' + helper + '\n}\n' + original + '\n'
            + (ROOT / 'tools/copy_spans_bench.rs').read_text(encoding='utf-8'))


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / 'compare.rs'
        path.write_text(source(), encoding='utf-8')
        exe = path.with_suffix('.exe' if os.name == 'nt' else '')
        subprocess.run(['rustc', '--edition=2024', '-O', str(path), '-o', str(exe)], check=True)
        subprocess.run([str(exe)], check=True)
