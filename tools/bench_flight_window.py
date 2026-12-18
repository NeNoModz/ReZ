"""Run python tools/bench_flight_window.py [--rust] from a source checkout.

--rust also compiles and runs the production helper's tests with rustc.
The Python comparison models graphics-send classification, not D3D12 or
frame time. Cold samples assume every eligible Touch is pending. Warm
samples reuse all maps. Each modeled Touch has one map of distinct textures.
"""
import argparse
import itertools
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import timeit


def forward(line, done, waited):
    # None stands for an unrelated queue, a write, or a signal.
    flights = [f for f in line if f is not None and f > done]
    live = [f for f in flights if f > waited]
    return live[-1] if live else None


def reverse(line, done, waited):
    covered = max(done, waited)
    return next((f for f in reversed(line) if f is not None and f > covered), None)


def verify():
    count = 0
    for mask, done, waited in itertools.product(range(64), range(8), range(8)):
        line = [i + 1 if mask & (1 << i) else None for i in range(6)]
        assert forward(line, done, waited) == reverse(line, done, waited)
        # Treat every subset as the set of shared dependencies for a given
        # title floor. Other wait sources (setup or helper sends) remain live.
        for title, base in itertools.product(range(8), repeat=2):
            old = max([base, waited] + [f for f in line if f and f > max(title, done)])
            new = max([base, waited] + [f for f in line if f and f > max(title, done, waited)])
            assert old == new
            count += 1
    print(f"Passed 4096 graphics-send selections and {count} combined wait comparisons")


def sample(n, keys):
    line = list(range(1, n + 1))
    waited = n // 2
    source = range(keys)

    def build():
        return dict.fromkeys(source, True)

    warm = [build() for _ in line]

    def classify(cold):
        flights = [(f, build() if cold else warm[f - 1]) for f in line if f > 0]
        latest = next((f for f, _ in reversed(flights) if f > waited), None)
        # A graphics send naming a resource absent from all live maps.
        named = any(-1 in t for f, t in flights if f > waited)
        return latest, named

    def select():
        return reverse(line, 0, waited)

    assert classify(True)[0] == classify(False)[0] == select()
    print(f"{n} flights x {keys} keys, cold path avoids {n} maps and {n * keys} inserts")
    for label, fn, repeats in [('cold', lambda: classify(True), 5),
                               ('warm', lambda: classify(False), 2000),
                               ('fence only', select, 2000)]:
        elapsed = statistics.median(timeit.repeat(fn, number=repeats, repeat=5))
        print(f"  {label:12s} {elapsed * 1e6 / repeats:10.2f} Python us/call")


def rust_tests():
    source = Path(__file__).resolve().parents[1] / 'crates/rez-gpu/src/host/flight_window.rs'
    with tempfile.TemporaryDirectory() as tmp:
        exe = Path(tmp) / ('flight_test.exe' if os.name == 'nt' else 'flight_test')
        subprocess.run(['rustc', '--edition=2024', '--test', str(source), '-o', str(exe)], check=True)
        subprocess.run([str(exe)], check=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--rust', action='store_true')
    args = parser.parse_args()
    if not __debug__:
        parser.error('Run without -O to enable comparison assertions')
    if args.rust:
        rust_tests()
    verify()
    for size in (256, 4096, 16384):
        sample(8, size)
