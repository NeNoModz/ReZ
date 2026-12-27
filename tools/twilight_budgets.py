"""Offline design worksheet only. No config, shader or game files are read or written."""
import argparse
import csv
import math
import sys

OUTPUTS = [(1920, 1080), (2560, 1440), (3440, 1440), (3840, 2160)]
# Fraction of a full XY grid. None means retain the user's selection.
# Zero means no additional RT work. Never remove title-required producers.
BASE = {
    "low": (0, 0.25, 0.25, 0.25),
    "performance": (0, 0.50, 0.50, 0.50),
    "medium": (0.50, 0.75, 0.75, 0.75),
    "high": (1, 1, 1, 1),
    "custom": (None,) * 4,
}


def row(output, render, level):
    ow, oh = output
    w, h = render
    if not (0 < w <= ow and 0 < h <= oh):
        raise ValueError("Use positive active dimensions without allocation padding or supersampling")
    scale = min(1.0, math.sqrt(ow * oh * 1920 * 1080) / (w * h))
    targets = ["keep" if x is None else 0 if x == 0 else round(max(0.25, x * scale), 5)
               for x in BASE[level]]
    tiles = ((w + 15) // 16) * ((h + 15) // 16)
    return [ow, oh, w, h, level, *targets, tiles, tiles * 8, (tiles * 8 + 65534) // 65535]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output", nargs=2, type=int, metavar=("OW", "OH"))
    p.add_argument("--render", nargs=2, type=int, metavar=("RW", "RH"))
    args = p.parse_args()
    if args.render and not args.output:
        p.error("--render needs --output")
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["output_w", "output_h", "render_w", "render_h", "preset",
                     "rt_reflections", "gi", "volume_xy", "ao", "tiles16",
                     "full_gather_groups_bound", "records_for_bound"])
    for out in [args.output] if args.output else OUTPUTS:
        for preset in BASE:
            writer.writerow(row(out, args.render or out, preset))


if __name__ == "__main__":
    main()
