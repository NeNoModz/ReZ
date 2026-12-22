"""Generate, compile and execute an isolated ScreenProbes binning experiment.

Use --model-only for a platform-independent source and differential check.
Otherwise supply --dxc and run in an x64 MSVC environment with WARP.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import random
import re
import subprocess

import check_amd_rt as audit

# Exact LF-normalized reviewed inputs. Only the terminal histogram changes.
SOURCES = {
    "ca91c1392fd098a4": "fc6516ba7c05dcaeb21f4d432b8b363aae8420d21266f7aa92a06665829ea2e2",
    "d5f6125b52723fc9": "ea6655c98b218baaf31b12d944bb2c856673cfd1e10845e2bd6ae62aec6079d9",
    "f76abe011ea678b3": "6236d92edbd31b9986d8a7d5a8923168838a0219b349b9a8068fbfb3d83a3835",
    "0f9382de73901605": "f509fa2be2f6da62f3beee0757105538dcccffab9058fcc33a84f0e3ee89ddf2",
}
MISS = 65535
MAX = 0xffffffff


def transform(source, digest):
    if hashlib.sha256(source.encode()).hexdigest() != digest:
        raise ValueError("Review changed ScreenProbes source before transforming")
    # Shared and Mixed differ in comments. WithFar renumbers the same loop.
    far = "uint _17271 = _108 + (_101 >> 5u);" in source
    start, base, key, valid, chosen, total, old = (
        (17271, 108, 17239, 17243, 17309, 17317, 17374) if far else
        (11344, 106, 11312, 11316, 11382, 11390, 11447)
    )
    begin = source.index(f"    uint _{start} = _{base} + (_101 >> 5u);")
    end = source.index("}\n\n[WaveSize(32)]\n[numthreads(64, 1, 1)]", begin)
    prefix, tail, suffix = source[:begin], source[begin:end], source[end:]
    assert f"bool _{valid} = 65535u != _{key};" in prefix
    assert "heap_RWBuffer_float4(" in prefix.splitlines()[-2]
    assert tail.count("GroupMemoryBarrierWithGroupSync();") == 12
    assert tail.count("Interlocked") == 1 and ".Store" not in tail
    assert tail.count(f"_{old}") == 2 and f", _{total}, _{old});" in tail
    assert suffix.count("comp_main();") == 1
    # Keep the exact descriptor load, shift, wrapping offset, clamp, and atomic.
    table = next(line for line in tail.splitlines() if "_87 + 192u" in line)
    addr = tail.index(f" = _{chosen} * 4u;")
    writes = tail[tail.rindex("\n", 0, addr) + 1:tail.index("\n", tail.index(".InterlockedAdd"))]
    assert len(writes.splitlines()) == 6
    writes = "\n".join(line[4:] for line in writes.splitlines())
    replacement = f"""    // Experimental tail. One elected lane per full uint key per Wave32.
    // The previous atomic value is unused. Two halves may add to one bin.
    // Validity depends only on the key. Every peer of a valid key is
    // valid too, so excluding sentinel lanes cannot change its count.
    if (_{valid})
    {{
        uint probePeers = WaveMatch(_{key}).x;
        if (WaveGetLaneIndex() == uint(firstbitlow(probePeers)))
        {{
        uint _{chosen} = _{key};
        uint _{total} = countbits(probePeers);
    {table}
{writes}
        }}
    }}
"""
    return prefix + replacement + suffix, (base, key, valid, tail, replacement)


def address(key, shift):
    pos = key * 4 & MAX
    raw = (pos + shift) & MAX
    return min(pos if raw < shift else raw, 2147483584) & ~3


def model():
    rng = random.Random(0x47eb8832)
    groups = [[MISS] * 64, [0] * 64, list(range(64)), list(range(32)) * 2,
              [MISS] * 32 + [MAX] * 32, [0, 0x10000, MISS, 0x10000 + MISS] * 16]
    specials = [0, 1, MISS, MAX, 0x40000001, 0x20000000, 0xffff0000]
    for i in range(2048):
        choices = specials + [rng.getrandbits(32) for _ in range(i % 68)]
        groups.append(rng.choices(choices, k=64))
    old_calls = new_calls = 0
    for i, keys in enumerate(groups):
        shift = [0, 1, 7, MAX, 128, rng.getrandbits(32)][i % 6]
        # Original selects the lowest remaining lane and clears every match,
        # including misses. The per-lane prefix popcount gives the lane index.
        old, new = Counter(), Counter()
        remaining = (1 << 64) - 1
        while remaining:
            first = (remaining & -remaining).bit_length() - 1
            chosen = keys[first]
            mask = sum(1 << j for j, k in enumerate(keys) if k == chosen)
            remaining &= ~mask
            if chosen != MISS:
                old[address(chosen, shift)] += mask.bit_count()
                old_calls += 1
        for wave in (keys[:32], keys[32:]):
            for lane, key in enumerate(wave):
                mask = sum(1 << j for j, k in enumerate(wave) if k == key)
                if key != MISS and (mask & -mask) == 1 << lane:
                    new[address(key, shift)] += mask.bit_count()
                    new_calls += 1
        assert old == new == Counter(address(k, shift) for k in keys if k != MISS)
    return dict(groups=len(groups), keys=64*len(groups), referenceAdds=old_calls, waveAdds=new_calls)


def fixture(parts, original):
    base, key, valid, tail, candidate = parts
    # Table and shifts share an upload. Only the output resource binding is
    # stubbed. Original needs two exact waves, candidate needs <=32 lanes.
    return f"""
ByteAddressBuffer table_lists : register(t0);
#define view_shifts table_lists
RWByteAddressBuffer histogram : register(u0);
RWByteAddressBuffer heap_RWByteAddressBuffer(uint slot) {{ return histogram; }}
groupshared uint _50[1027];
#ifdef FORCE_32
[WaveSize(32)]
#endif
[numthreads(64, 1, 1)]
void main(uint tid : SV_GroupIndex, uint3 group : SV_GroupID)
{{
    uint _87 = 0u;
    uint _{key} = table_lists.Load(32u + 4u * (64u * group.x + tid));
    bool _{valid} = 65535u != _{key};
""" + (f"""
    if (tid == 0u) _50[1026] = 0u;
    GroupMemoryBarrierWithGroupSync();
    uint first = 0u;
    if (WaveIsFirstLane()) InterlockedAdd(_50[1026], 32u, first);
    uint _101 = WaveReadLaneFirst(first) + WaveGetLaneIndex();
    uint _{base} = 1024u;
""" + tail if original else candidate) + "}\n"


SCALAR = """
ByteAddressBuffer inputs : register(t0);
RWByteAddressBuffer histogram : register(u0);
[numthreads(64, 1, 1)]
void main(uint tid : SV_GroupIndex, uint3 group : SV_GroupID)
{
    uint key = inputs.Load(32u + 4u * (64u * group.x + tid));
    if (key != 65535u)
    {
        uint offset = key << 2;
        uint shift = inputs.Load(4u);
        if (shift <= 0xffffffffu - offset) offset += shift;
        uint address = min(offset, 0x7fffffc0u) & 0xfffffffcu;
        histogram.InterlockedAdd(address, 1u);
    }
}
"""


def warp(dxc, parts, out):
    directory = out / "warp"
    directory.mkdir()
    shaders = {"scalar": SCALAR}
    for name, data in parts.items():
        for mode in ["original", "candidate", "portable"]:
            shaders[f"{name}-{mode}"] = fixture(data, mode == "original")
    for name, shader in shaders.items():
        # A second fixture folds only the final byte address, after the
        # production overflow fallback and clamp. Avoids a 2 GiB WARP buffer.
        start = shader.index(".InterlockedAdd(") + len(".InterlockedAdd(")
        end = shader.index(", ", shader.index(" + 0,", start) if name != "scalar" else start)
        folded = shader[:start] + "(" + shader[start:end] + ") & 4095u" + shader[end:]
        for suffix, text in [("", shader), ("-fold", folded)]:
            path = directory / f"{name}{suffix}.hlsl"
            path.write_text(text, encoding="utf-8")
            audit.compile_shader(dxc, path, directory, "bin", path.with_suffix(".dxil").name,
                                 [] if name.endswith("portable") or name == "scalar" else ["FORCE_32"])
    source = Path(__file__).with_name("rt_probe_warp.cpp").resolve()
    subprocess.run(["cl", "/nologo", "/std:c++17", "/EHsc", "/O2", str(source),
                    "d3d12.lib", "dxgi.lib"], cwd=directory, check=True)
    result = subprocess.run([str((directory / "rt_probe_warp.exe").resolve())],
                            cwd=directory, stdout=subprocess.PIPE, text=True)
    print(result.stdout, flush=True)
    (out / "warp-results.txt").write_text(result.stdout, encoding="utf-8")
    result.check_returncode()
    if "PROBE_BINS_WARP_OK" not in result.stdout:
        raise RuntimeError("Missing WARP proof")
    return result.stdout.splitlines()


def compile_pair(dxc, original, candidate, out, folder, defines):
    relative = Path(folder) / original.with_suffix(".dxil").name
    row = {}
    for mode, source in [("reference", original), ("probes", candidate)]:
        entry = row[mode] = audit.compile_shader(dxc, source, out, mode, relative, defines)
        asm = (out / "asm" / mode / relative).with_suffix(".asm").read_text(encoding="utf-8")
        ops = Counter(re.findall(r"\bcall\s+[^@\n]*@dx\.op\.(\w+)", asm))
        for name in ["barrier", "waveMatch", "rayQuery_TraceRayInline", "bufferStore"]:
            entry[name] = ops[name]
        # DXIL identifies operations by their first integer argument. DXC
        # may use a shared/renamed intrinsic spelling; opcode 165 is WaveMatch.
        entry["waveMatch"] = len(re.findall(
            r"\bcall\s+[^@\n]*@dx\.op\.[\w.]+\(\s*i32\s+165\b", asm))
    ref, trial = row["reference"], row["probes"]
    for name in ["flags", "atomicBinOp", "rayQuery_TraceRayInline", "bufferStore"]:
        assert ref[name] == trial[name], (relative, name, row)
    assert ref["allocations"] and ref["atomicBinOp"] == 1
    print(relative, "compiled pair", json.dumps(row, sort_keys=True), flush=True)
    assert not ref["waveMatch"] and trial["waveMatch"] == 1, (relative, row)
    assert ref["barrier"] > trial["barrier"] == 1, (relative, row)
    print(relative, "DXIL barrier calls", ref["barrier"], "->", trial["barrier"], flush=True)
    return relative.as_posix(), row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--model-only", action="store_true")
    group.add_argument("--dxc")
    args = parser.parse_args()
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    out = args.out
    overlay = out / "source"
    overlay.mkdir(parents=True)
    (overlay / "rt_geometry.hlsli").write_bytes((audit.AMD / "rt_geometry.hlsli").read_bytes())
    parts, rows = {}, {}
    for name, digest in SOURCES.items():
        file = audit.AMD / f"{name}.compute.hlsl"
        result, data = transform(file.read_text(encoding="utf-8"), digest)
        (overlay / file.name).write_bytes(result.encode("utf-8"))
        shape = "far" if data[0] == 108 else "near"
        assert data == parts.setdefault(shape, data)
        # Each generated shader must reconstruct the audited input exactly.
        assert result.count(data[4]) == 1
        assert hashlib.sha256(result.replace(data[4], data[3]).encode()).hexdigest() == digest
    assert len(parts) == 2
    report = {"model": model(), "files": rows, "warp": None,
              "note": "Synthetic counts and static DXIL, no GPU timings or frame rate."}
    print(report["model"], flush=True)
    if args.dxc:
        for file in sorted(overlay.glob("*.hlsl")):
            for folder, defines in [("", []), ("rt-uncapped", [audit.VARIANTS["rt-uncapped"]])]:
                name, row = compile_pair(args.dxc, audit.AMD / file.name, file, out, folder, defines)
                rows[name] = row
        assert len(rows) == 8
        report["warp"] = warp(args.dxc, parts, out)
    (out / "summary.json").write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
