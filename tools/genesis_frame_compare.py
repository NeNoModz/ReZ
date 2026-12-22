"""Compare paired native-frame captures of Genesis I and Genesis II."""
import argparse
import csv
import json
import math
from pathlib import Path
from statistics import mean, median


def capture(path):
    with Path(path).open(encoding="utf-8-sig", newline="") as file:
        reader = csv.DictReader(file)
        if not reader.fieldnames or "MsBetweenPresents" not in reader.fieldnames:
            raise ValueError(f"{path}: expected MsBetweenPresents")
        vals = []
        identity = None
        for row in reader:
            # Mixed processes or swap chains do not describe one native frame stream.
            current = tuple(row.get(key) for key in ("Application", "ProcessID", "SwapChainAddress"))
            if identity is None:
                identity = current
            if current != identity:
                raise ValueError(f"{path}: filter to one process and swap chain")
            ms = float(row["MsBetweenPresents"])
            if not math.isfinite(ms) or ms <= 0:
                raise ValueError(f"{path}: invalid frame time {ms}")
            vals.append(ms)
    if len(vals) < 1000:
        raise ValueError(f"{path}: capture at least 1,000 native frames")
    return vals


def metrics(frames):
    longest = sorted(frames, reverse=True)
    total = math.fsum(frames)
    return {
        "native_fps": 1000 * len(frames) / total,
        "low_1pct_fps": 1000 / mean(longest[:math.ceil(len(frames) / 100)]),
        "low_0_1pct_fps": 1000 / mean(longest[:math.ceil(len(frames) / 1000)]),
        "spikes_over_50ms_per_min": sum(ms > 50 for ms in frames) * 60000 / total,
        "worst_ms": longest[0],
    }


def compare(pairs):
    if len(pairs) < 3:
        raise ValueError("Supply at least three matched Genesis I and II capture pairs")
    runs = []
    for baseline, trial in pairs:
        a, b = metrics(capture(baseline)), metrics(capture(trial))
        runs.append({key: b[key] - a[key] for key in a})
    deltas = {key: median(run[key] for run in runs) for key in runs[0]}
    faster = sum(run["native_fps"] > 0 and run["low_1pct_fps"] > 0 for run in runs)
    passes = (faster > len(runs) / 2
              and deltas["low_0_1pct_fps"] >= 0
              and deltas["spikes_over_50ms_per_min"] <= 0
              and deltas["worst_ms"] <= 0)
    return {"frame_time_check_passed": passes, "median_paired_delta": deltas, "paired_deltas": runs}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pair", action="append", nargs=2, metavar=("GENESIS_I", "GENESIS_II"),
                        required=True)
    args = parser.parse_args()
    try:
        result = compare(args.pair)
    except (OSError, TypeError, ValueError) as err:
        parser.error(str(err))
    print(json.dumps(result, indent=2))
    raise SystemExit(0 if result["frame_time_check_passed"] else 1)
