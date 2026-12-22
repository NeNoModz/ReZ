"""Opt-in exact logical-wave exchange fast path for an existing shader.
Writes only an explicitly requested new output file. No installation.
"""
import argparse
import hashlib
from pathlib import Path

def rewrite(src, force_wave64=True):
    def once(old,new):
        nonlocal src
        if src.count(old)!=1:
            raise ValueError("Unexpected source anchor: "+old[:80])
        src=src.replace(old,new)
    once("groupshared uint wave_flags[8];",
         "groupshared uint wave_flags[8];\n"
         "groupshared uint rez_wave_layout[4];")
    if force_wave64:
        once("\n[numthreads(256, 1, 1)]", "\n[WaveSize(64)]\n[numthreads(256, 1, 1)]")
    once("    if (gi < 8u) wave_flags[gi] = 0u;\n    GroupMemoryBarrierWithGroupSync();",
         """    if (gi < 8u) wave_flags[gi] = 0u;
    // All 256 invocations reach this point. A representative in a full
    // homogeneous physical wave proves that its entire logical 64-thread
    // group occupies that wave. Check every logical group's representative.
    bool rez_homogeneous = WaveActiveAllEqual(gi >> 6u)
                        && WaveActiveCountBits(true) == 64u
                        && WaveGetLaneCount() == 64u;
    if ((gi & 63u) == 0u) rez_wave_layout[gi >> 6u] = rez_homogeneous ? 1u : 0u;
    GroupMemoryBarrierWithGroupSync();
    // Identical for every thread in the group; a mixed layout retains all
    // synchronization and memory behavior of the original exchanges.
    const bool rez_native_waves =
        (rez_wave_layout[0] & rez_wave_layout[1] &
         rez_wave_layout[2] & rez_wave_layout[3]) != 0u;""")
    for i in range(2):
        expr=f"{i}u * 4u + (gi >> 6u)"
        once(f"    if (live && vcc) wave_flags[{expr}] = 1u;\n"
             f"    GroupMemoryBarrierWithGroupSync();\n"
             f"    bool wave_any{i} = wave_flags[{expr}] != 0u;",
             f"""    bool wave_any{i};
    if (rez_native_waves)
    {{
        // All lanes are still executing; live is the emulated EXEC guard.
        wave_any{i} = WaveActiveAnyTrue(live && vcc);
    }}
    else
    {{
        if (live && vcc) wave_flags[{expr}] = 1u;
        GroupMemoryBarrierWithGroupSync();
        wave_any{i} = wave_flags[{expr}] != 0u;
    }}""")
    return src

if __name__ == "__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("source",type=Path)
    p.add_argument("output",type=Path)
    p.add_argument("--auto",action="store_true",help="Let driver select wave size; runtime layout check still required")
    a=p.parse_args()
    expected="2cbbda5cf0409753ea184c27b2a188a021b4837d040724c9e2f124fe2f78639e"
    if hashlib.sha256(a.source.read_bytes()).hexdigest()!=expected:
        raise SystemExit("Unknown source bytes; re-review before applying")
    text=a.source.read_text(encoding="utf8")
    out=rewrite(text,not a.auto)
    with a.output.open("x",encoding="utf8",newline="\n") as f:f.write(out)
    print("source SHA256",hashlib.sha256(a.source.read_bytes()).hexdigest())
    print("result SHA256",hashlib.sha256(a.output.read_bytes()).hexdigest())
