"""Check triangle-only AMD queries. Pass --dxc PATH to compile both modes and inspect DXIL."""
import argparse
from collections import Counter
import hashlib
import io
import json
import zipfile
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
AMD = ROOT / "shaders/replace-amd"
SKIP = "RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES"


def check_sources():
    rt = (ROOT / "crates/rez-gpu/src/rt.rs").read_text(encoding="utf-8")
    descriptors = rt.split("D3D12_RAYTRACING_GEOMETRY_DESC {")[1:]
    assert descriptors and all(
        d.strip().startswith("Type: D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES,")
        for d in descriptors
    ), "Review BLAS geometry before enabling triangle-only queries"
    assert not re.search(r"\bAABBs\s*:", rt)
    emitter = (ROOT / "crates/rez-shader/src/emit/rayquery.rs").read_text(encoding="utf-8")
    assert emitter.count("site.flags | " + SKIP) >= 2
    header = (AMD / "rt_geometry.hlsli").read_text(encoding="utf-8")
    assert "#define REZ_RT_TRIANGLE_ONLY 1" in header
    assert "#define REZ_RT_FLAGS(flags) flags\n" in header
    assert f"#define REZ_RT_FLAGS(flags) ((flags) | {SKIP})" in header
    programs = []
    unchanged = switched = 0
    for path in sorted(AMD.glob("*.hlsl*")):
        source = re.sub(r"//.*", "", path.read_text(encoding="utf-8"))
        uses_flags = re.search(r'#include "(rt_geometry|trace_shadow_rays)\.hlsli"', source)
        if path.suffix == ".hlsl" and ("void rt_count(" in source or uses_flags):
            programs.append(path)
        queries = re.findall(r"RayQuery<([^>]+)>", source)
        args = re.findall(r"TraceRayInline\([^,]+,\s*([^,]+),", source)
        assert len(queries) == len(args), path
        for flags, arg in zip(queries, args):
            if SKIP in flags:
                unchanged += 1
                continue
            assert '#include "rt_geometry.hlsli"' in source, path
            assert flags.startswith("REZ_RT_FLAGS(") and flags.endswith(")"), path
            assert "SKIP_TRIANGLES" not in flags + arg, path
            # Never combine skip-procedural with dynamic skip-triangles (0x100).
            assert re.fullmatch(r"RAY_FLAG_[A-Z_]+( \| RAY_FLAG_[A-Z_]+)*", arg) or (
                re.fullmatch(r"\d+u", arg) and int(arg[:-1]) < 256
            ), (path, arg)
            switched += 1
    print(f"{switched} switchable declarations, {unchanged} already specialized, {len(programs)} programs")
    assert switched and unchanged and programs
    return programs


REFERENCE = "3db175225b26a103183c90fa93a3a38f0e8500ac65eafef30624808dc7fcef34"
VARIANTS = {"rt-uncapped": "AMD_VARIANT_NO_CAND_CAP", "shadow-merge": "AMD_VARIANT_SHADOW_TILE_MERGE"}
METRICS = ("bytes", "allocations", "triangleOnly", "atomicBinOp", "waveActiveCountBits", "waveIsFirstLane")


def original_sources(tmp):
    archive = subprocess.check_output(
        ["git", "archive", "--format=zip", REFERENCE, "shaders/replace-amd"], cwd=ROOT
    )
    with zipfile.ZipFile(io.BytesIO(archive)) as files:
        files.extractall(tmp)
    return Path(tmp) / "shaders/replace-amd"


def counter_operations(text):
    # DXIL.rst, opcode table. DXC may share one intrinsic spelling between
    # WaveAllBitCount (135) and WavePrefixBitCount (136). Only count calls.
    calls = re.findall(r"\bcall\s+[^@\n]*@dx\.op\.([\w.]+)\(\s*i32\s+(\d+)\b", text)
    return Counter(f"{op} {name}" for name, op in calls if op in {"78", "110", "135", "136"})


def check_counter_parser():
    sample = """
      declare i32 @dx.op.waveBitCount(i32, i1)
      %1 = call i32 @dx.op.waveBitCount(i32 135, i1 true)
      %2 = call i32 @dx.op.waveBitCount(i32 136, i1 true)
      %3 = call i32 @dx.op.waveAllBitCount.i1(i32 135, i1 false)
    """
    ops = counter_operations(sample)
    assert ops == {"135 waveBitCount": 1, "136 waveBitCount": 1, "135 waveAllBitCount.i1": 1}


def inspect_dxil(blob, assembly):
    text = assembly.read_text(encoding="utf-8", errors="replace")
    calls = re.findall(r"\bcall\s+[^@\n]*@dx\.op\.(\w+)", text)
    counts = Counter(calls)
    ops = counter_operations(text)
    flags = re.findall(r"call i32 @dx\.op\.allocateRayQuery\(i32 178, i32 (\d+)\)", text)
    assert len(flags) == counts["allocateRayQuery"], (assembly, "unparsed ray flags")
    return {
        "bytes": blob.stat().st_size,
        "sha256": hashlib.sha256(blob.read_bytes()).hexdigest(),
        "allocations": len(flags),
        "triangleOnly": sum(bool(int(v) & 0x200) for v in flags),
        "flags": dict(Counter(flags)),
        "atomicBinOp": counts["atomicBinOp"],
        "counterOperations": dict(ops),
        "waveActiveCountBits": sum(n for key, n in ops.items() if key.startswith("135 ")),
        "waveIsFirstLane": counts["waveIsFirstLane"],
    }


def compile_shader(dxc, source, out, mode, relative, defines):
    blob = out / mode / relative
    assembly = (out / "asm" / mode / relative).with_suffix(".asm")
    for path in (blob, assembly):
        path.parent.mkdir(exist_ok=True, parents=True)
    command = [dxc, "-nologo", "-T", "cs_6_6", "-E", "main", "-HV", "2021", "-O3", "-Qstrip_reflect"]
    for define in defines:
        command.extend(["-D", define if "=" in define else define + "=1"])
    subprocess.run([*command, str(source), "-Fo", str(blob), "-Fc", str(assembly)], check=True)
    return inspect_dxil(blob, assembly)


def compare(row, counters):
    original, baseline, candidate = (row[k] for k in ("original", "baseline", "candidate"))
    assert baseline["flags"] == original["flags"], "baseline changed traversal flags"
    expected = Counter()
    for flags, n in baseline["flags"].items():
        expected[str(int(flags) | 0x200)] += n
    assert candidate["flags"] == expected, "unexpected candidate traversal flags"
    if not counters:
        assert baseline["sha256"] == original["sha256"], "unrelated baseline DXIL changed"
    elif "diagnostics" in row:
        assert row["diagnostics"]["sha256"] == original["sha256"], "restored counters changed DXIL"
    for metric in ("atomicBinOp", "waveActiveCountBits", "waveIsFirstLane"):
        assert candidate[metric] == baseline[metric], f"specialization changed {metric}"
        assert baseline[metric] <= original[metric], f"more {metric}"


def compile_modes(dxc, programs, out, diagnostics):
    rows = {}
    errors = []
    with tempfile.TemporaryDirectory() as tmp:
        original = original_sources(tmp)
        for path in programs:
            source = path.read_text(encoding="utf-8")
            counters = "void rt_count(" in source
            modes = {
                "original": (original / path.name, []),
                "baseline": (path, ["REZ_RT_TRIANGLE_ONLY=0"]),
                "candidate": (path, []),
            }
            if diagnostics and counters:
                modes["diagnostics"] = (path, ["REZ_RT_COUNTS", "REZ_RT_TRIANGLE_ONLY=0"])
            variants = {"": []}
            variants.update({folder: [define] for folder, define in VARIANTS.items() if define in source})
            for folder, variant in variants.items():
                relative = Path(folder) / path.with_suffix(".dxil").name
                print(f"Comparing {relative}", flush=True)
                row = rows[relative.as_posix()] = {}
                for name, (file, defines) in modes.items():
                    row[name] = compile_shader(dxc, file, out, name, relative, variant + defines)
                try:
                    compare(row, counters)
                except AssertionError as exc:
                    errors.append(f"{relative}: {exc}")
    totals = {}
    for name in ("original", "baseline", "candidate", "diagnostics"):
        group = [r[name] for r in rows.values() if name in r]
        if group:
            totals[name] = {"files": len(group), **{k: sum(r[k] for r in group) for k in METRICS}}
            operations = Counter()
            for record in group:
                operations.update(record["counterOperations"])
            totals[name]["counterOperations"] = dict(operations)
    if not totals["original"]["allocations"]:
        errors.append("No ray queries detected in reference set")
    for metric in ("atomicBinOp", "waveActiveCountBits"):
        if totals["baseline"][metric] >= totals["original"][metric]:
            errors.append(f"No reduction in {metric} across counter shaders")
    report = {"reference": REFERENCE, "totals": totals, "errors": errors, "files": rows}
    (out / "summary.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(totals, indent=2))
    if errors:
        raise SystemExit("\n".join(errors))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dxc", help="DXC executable for full compilation checks")
    parser.add_argument("--out", type=Path, help="Keep shader overlays, assembly and summary.json")
    parser.add_argument("--diagnostics", action="store_true", help="Also restore counters on instrumented shaders")
    options = parser.parse_args()
    check_counter_parser()
    programs = check_sources()
    if options.dxc:
        if options.out:
            compile_modes(options.dxc, programs, options.out, options.diagnostics)
        else:
            with tempfile.TemporaryDirectory() as out:
                compile_modes(options.dxc, programs, Path(out), options.diagnostics)
    elif options.out or options.diagnostics:
        parser.error("--out and --diagnostics require --dxc")
