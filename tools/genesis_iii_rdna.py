"""Opt-in RDNA3 experiment on a fresh, disposable Alpha 2 clone.

    python tools/genesis_alpha2.py prepare ../trial
    python tools/genesis_iii_rdna.py ../trial --dxc dxc --dxv dxv --apply

Omit --apply for a validation-only run. Discard the clone on any error.
Run before building the engine. This measures DXIL, not GPU time or image quality.
"""
import argparse
from collections import Counter
import hashlib
from pathlib import Path
import re
import subprocess
import tempfile

SHADERS = (
    "1250dc0656b3c091", "221925bf9ed4e06e", "22f3f0f74693bff9", "534b3645dd344ab2",
    "693d1d787d4a22eb", "7ec122fc9eedf367", "813783478ebb80e6", "a41f0b553a07e79d",
    "fb515ca95d694c18", "ffd9788ba9fec033",
)
# SHA256 of sorted (filename || generated UTF-8 source) pairs. Re-review all
# straight-line blocks and variant coverage before accepting a new digest.
ALPHA2 = "54f2ed7b5bbf257829d05f07bde63112adbff2fa035a4f1b8a18cfe60dd99900"
LEADER = re.compile(
    r"^    uint4 (_\d+) = WaveActiveBallot\(true\);\n"
    r"    uint (_\d+) = firstbitlow\(\1\.x\);\n"
    r"(?=    uint _\d+ = WaveReadLaneAt\(_\d+, \2\);)", re.M)

# Additional one-use leader ballots in traversal. Only allow the reviewed
# integer address calculations between the ballot and the same-block read.
TRAVERSAL_READS = {
    "1250dc0656b3c091": 12, "693d1d787d4a22eb": 6, "7ec122fc9eedf367": 6,
    "fb515ca95d694c18": 12, "ffd9788ba9fec033": 12,
}
TRAVERSAL = re.compile(
    r"^( +)uint4 (?P<mask>_\d+) = WaveActiveBallot\(true\);\n"
    r"(?P<keep>(?:\1uint _\d+ = 516u \| _\d+;\n"
    r"(?:\1uint _\d+ = _\d+ & 65535u;\n"
    r"\1uint64_t _\d+ = \(uint64_t\(_\d+\) \| \(uint64_t\(_\d+\) << 32ull\)\) >> 8ull;\n"
    r"\1uint _\d+ = uint\(_\d+\);\n"
    r"\1uint _\d+ = uint\(_\d+ >> 32ull\);\n)?)?"
    r"\1uint _\d+ = )WaveReadLaneAt\((?P<value>_\d+), firstbitlow\((?P=mask)\.x\)\);$", re.M)


def rewrite(source):
    # These are Wave32 compute shaders without pixel helper lanes. Every
    # executing lane contributes its own bit to ballot(true).x, so firstbitlow
    # never sees zero and selects ReadLaneFirst's lane even in partial waves.
    # The three reads precede the next branch and share the same active set.
    match = LEADER.search(source)
    if not match or source.count("[WaveSize(32)]") != 1 or "AMD_VARIANT" in source:
        raise ValueError("Unexpected Wave32 block or variant")
    ballot, index = match.groups()
    end = source.index("\n    if (", match.end())
    block = source[match.end():end]
    reads = rf"WaveReadLaneAt\((_[0-9]+), {index}\)"
    updated, count = re.subn(reads, r"WaveReadLaneFirst(\1)", block)
    result = source[:match.start()] + updated + source[end:]
    masks = [m["mask"] for m in TRAVERSAL.finditer(result)]
    result = TRAVERSAL.sub(r"\g<keep>WaveReadLaneFirst(\g<value>);", result)
    removed = "|".join([ballot, index, *masks])
    if count != 3 or "WaveActiveBallot(true)" in result or re.search(rf"\b({removed})\b", result):
        raise ValueError("Unexpected first-lane uses")
    return result


def inputs(stage):
    if stage == Path(__file__).resolve().parents[1] or (stage / "target").exists():
        raise ValueError("Use a separate unbuilt Alpha 2 clone")
    manifest = (stage / "alpha2-expected.txt").read_text("ascii").splitlines()
    if len(set(manifest)) != 76 or not (stage / ".git").is_dir():
        raise ValueError("Missing Alpha 2 stage")
    digest = hashlib.sha256()
    sources = {}
    for shader in SHADERS:
        path = stage / "shaders" / "replace-amd" / (shader + ".compute.hlsl")
        if path.resolve() != path or path.with_suffix(".dxil").name not in manifest:
            raise ValueError(f"Unexpected staged path {path}")
        data = path.read_bytes()
        digest.update(path.name.encode() + data)
        sources[path] = data.decode()
    if digest.hexdigest() != ALPHA2:
        raise ValueError("Expected unmodified Alpha 2 shaders. Prepare a new clone.")
    return sources


def measure(args, directory, path, source):
    shader = directory / path.name
    shader.write_bytes(source.encode())
    binary = shader.with_suffix(".dxil")
    listing = shader.with_suffix(".ll")
    subprocess.run([args.dxc, "-T", "cs_6_6", "-E", "main", "-HV", "2021", "-O3",
                    "-Qstrip_reflect", "-I", path.parent, "-Fo", binary, "-Fc", listing,
                    shader], check=True)
    subprocess.run([args.dxv, binary], check=True, stdout=subprocess.PIPE)
    ir = listing.read_text("utf-8")
    if "; WaveSize=32" not in ir:
        raise ValueError(f"Missing Wave32 metadata in {path.name}")
    ops = Counter(re.findall(r"call .*?@dx\.op\.(\w+(?:\.\w+)*)\(", ir))
    ops["firstbitlow"] = ir.count("; FirstbitLo(")
    ops["branches"] = ir.count("br i1 ")
    return ops, len(re.findall(r"^  %\d+ = ", ir, re.M))


def check_delta(path, before, after, old, new):
    extra = TRAVERSAL_READS.get(path.name.split(".")[0], 0)
    ballots, reads = 1 + extra, 3 + extra
    delta = {key: before[key] - after[key] for key in before.keys() | after.keys()
             if before[key] != after[key]}
    # Each removed ballot also eliminates its .x extraction and firstbitlow.
    if delta != {"waveActiveBallot": ballots, "firstbitlow": ballots, "unaryBits.i32": ballots,
                 "waveReadLaneAt.i32": reads, "waveReadLaneFirst.i32": -reads} or old - new != 3 * ballots:
        raise ValueError(f"Unexpected DXIL change in {path.name}: {delta}, SSA {old} -> {new}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("stage", type=Path)
    parser.add_argument("--dxc", default="dxc")
    parser.add_argument("--dxv", default="dxv")
    parser.add_argument("--apply", action="store_true")
    args = parser.parse_args()
    stage = args.stage.resolve()
    sources = inputs(stage)
    updates = {}
    total = 0
    with tempfile.TemporaryDirectory() as tmp:
        for path, source in sources.items():
            updates[path] = rewrite(source)
            before, old = measure(args, Path(tmp), path, source)
            after, new = measure(args, Path(tmp), path, updates[path])
            check_delta(path, before, after, old, new)
            total += old - new
            print(f"{path.name} SSA {old} -> {new}")
    if args.apply:
        inputs(stage)  # Recheck the entire input set after compiling both versions.
        for path, updated in updates.items():
            with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
                out.write(updated.encode())
            Path(out.name).replace(path)
    print(f"{'Applied' if args.apply else 'Validated only'}: {len(updates)} shaders, {total} fewer SSA definitions")


if __name__ == "__main__":
    main()
