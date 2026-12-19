"""Compare DXC -Fc output for the four Genesis shadow experiments."""
import csv
from collections import defaultdict
from pathlib import Path
import re
import sys


def peak_live(text, traversal=False):
    """Count DXIL SSA names live at instruction boundaries, with edge-specific phi uses."""
    body = text.split("define void @main() {", 1)[1].split("\n}", 1)[0]
    # A DXIL switch is one terminator. Join its default and case targets.
    body = re.sub(r"(?m)^  switch [^\n]+\[[^\]]*\]", lambda m: m[0].replace("\n", " "), body)
    proceed = set(map(int, re.findall(r"%([0-9]+) = call i1 @dx\.op\.rayQuery_Proceed", body)))
    blocks = {0: []}
    successors = defaultdict(set)
    edge_uses = defaultdict(set)
    block = 0
    for line in body.splitlines():
        if line.startswith("; <label>:"):
            block = int(line.split(":")[1].split()[0])
            blocks[block] = []
            continue
        code = line.partition(";")[0].strip()
        if not code:
            continue
        assert not code.startswith("indirectbr ")
        if code.startswith("switch "):
            assert code.endswith("]")
        result = None
        if code.startswith("%"):
            dest, code = code.split(" = ", 1)
            result = int(dest[1:])
        if code.startswith("phi "):
            inputs = re.findall(r"\[\s*([^,]+), %(\d+)\s*\]", code)
            assert inputs and len(inputs) == code.count("[")
            for value, pred in inputs:
                if value.startswith("%"):
                    edge_uses[int(pred), block].add(int(value[1:]))
            uses = []
        else:
            for target in re.findall(r"label %(\d+)", code):
                successors[block].add(int(target))
            uses = list(map(int, re.findall(r"%(\d+)", re.sub(r"label %\d+", "", code))))
        blocks[block].append((result, uses))

    live_in = {b: set() for b in blocks}
    live_out = {b: set() for b in blocks}
    gen, kill = {}, {}
    for b, instructions in blocks.items():
        gen[b], kill[b] = set(), set()
        for dest, uses in instructions:
            gen[b].update(set(uses) - kill[b])
            if dest is not None:
                kill[b].add(dest)
    changed = True
    while changed:
        changed = False
        for b in reversed(blocks):
            out = set()
            for target in successors[b]:
                out.update(live_in[target], edge_uses[b, target])
            live_out[b] = out
            incoming = gen[b] | (out - kill[b])
            if incoming != live_in[b]:
                live_in[b] = incoming
                changed = True
    assert not live_in[0]
    peak = 0
    for b, instructions in blocks.items():
        live = live_out[b].copy()
        if not traversal:
            peak = max(peak, len(live))
        for dest, uses in reversed(instructions):
            live.discard(dest)
            live.update(uses)
            if not traversal or dest in proceed:
                peak = max(peak, len(live))
        assert live == live_in[b]
    return peak


def metrics(path):
    text = path.read_text()
    return (len(re.findall(r"^  %\d+ = ", text, re.M)),
            text.count("load i32, i32*"), path.with_suffix(".dxil").stat().st_size,
            text.count("call void @dx.op.rayQuery_TraceRayInline"), peak_live(text))


if __name__ == "__main__":
    root = Path(sys.argv[1])
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["shader", "variant", "ssa", "loads_i32", "bytes", "trace_sites", "peak_live"])
    paths = sorted((root / "base").glob("*/*.ll"))
    assert len(paths) == 40
    for path in paths:
        name = path.relative_to(root / "base")
        for variant in ("base", "math", "conv", "both"):
            candidate = root / variant / name
            if variant == "both" and not candidate.exists():
                assert (root / "math" / name.with_suffix(".hlsl")).read_bytes() == path.with_suffix(".hlsl").read_bytes()
                candidate = root / "conv" / name
            row = metrics(candidate)
            if variant == "base":
                sites = row[3]
            assert row[3] == sites
            writer.writerow([name.as_posix(), variant, *row])
