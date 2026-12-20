"""Opt-in RDNA 2/3 experiment on a fresh, disposable Alpha 2 clone.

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

# Number of packed address shifts to lower. On three non-tiled shaders the
# change added branches with the pinned DXC, so only simplify their vote counts.
TILED = {
    "1250dc0656b3c091": 24, "221925bf9ed4e06e": 6, "22f3f0f74693bff9": 6, "534b3645dd344ab2": 12,
    "693d1d787d4a22eb": 12, "7ec122fc9eedf367": 12, "813783478ebb80e6": 12, "a41f0b553a07e79d": 12,
    "fb515ca95d694c18": 24, "ffd9788ba9fec033": 24,
}
UNTILED = {
    "43ce3255529b200a": 8, "881646f629ed5b13": 0, "9701445db7a7e2f9": 2, "9ad3577822ed8af2": 4,
    "a96bb7e19625fc8d": 0, "b1e1f8b58b12a8bb": 0, "c2d3fdeffa839418": 8, "d50c03da6d935d87": 4,
    "e9c39e7efe3c508d": 8, "f656e96a62bb116b": 2,
}
SHADERS = {**TILED, **UNTILED}
# SHA256 of sorted (filename || generated UTF-8 source) pairs. Re-review all
# straight-line blocks and variant coverage before accepting a new digest.
ALPHA2 = "54f2ed7b5bbf257829d05f07bde63112adbff2fa035a4f1b8a18cfe60dd99900"
UNTILED_ALPHA2 = "0f3a503ff79577c3b57217f6cc6e087b82315b9eac749243dc73472bc41d4fb7"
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


def rewrite_leaders(source):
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


VOTES = re.compile(
    r"^( +)uint4 (_\d+) = WaveActiveBallot\((_\d+)\);\n"
    r"\1uint (_\d+) = countbits\(\2\.x\);$", re.M)
PACKED = r"\(uint64_t\((_\d+)\) \| \(uint64_t\((_\d+)\) << 32ull\)\) >> 8ull"
INLINE = re.compile(r"\buint\(" + PACKED + r"\)")
PAIR = re.compile(r"^( +)uint64_t (_\d+) = " + PACKED + ";$", re.M)


def rewrite_addresses(source, expected):
    # A logical right shift of (hi:lo) by eight has low word (lo>>8)|(hi<<24)
    # and high word hi>>8. Keep the two words together at the definition site.
    # The reviewed inputs are uint locals, so both shifts are unsigned.
    pairs = [m[2] for m in PAIR.finditer(source)]
    result, inline = INLINE.subn(r"((\1 >> 8u) | (\2 << 24u))", source)
    if inline + len(pairs) != expected:
        raise ValueError("Unexpected packed address count")
    if not pairs:
        return result
    names = "|".join(pairs)
    if len(set(pairs)) != len(pairs) or len(re.findall(rf"\b(?:{names})\b", source)) != 3 * len(pairs):
        raise ValueError("Unexpected packed address uses")
    result = PAIR.sub(r"\1uint2 \2 = uint2((\3 >> 8u) | (\4 << 24u), \4 >> 8u);", result)
    for suffix, lane in (("", "x"), (" >> 32ull", "y")):
        cast = re.compile(rf"\buint\(({names}){suffix}\)")
        if sorted(cast.findall(result)) != sorted(pairs):
            raise ValueError(f"Unexpected packed address word {lane}")
        result = cast.sub(r"\1." + lane, result)
    return result


def rewrite(source, shader):
    if shader not in SHADERS or source.count("[WaveSize(32)]") != 1 or "AMD_VARIANT" in source:
        raise ValueError("Unexpected Wave32 shader or variant")
    if shader in TILED:
        source = rewrite_leaders(source)
    # Wave32 fits in ballot.x, including partial and empty predicate masks.
    # Keep the original predicate, zero guard, float sum and normalization.
    masks = [m[2] for m in VOTES.finditer(source)]
    result = VOTES.sub(r"\1uint \4 = WaveActiveCountBits(\3);", source)
    if len(masks) != (3 if shader in TILED else 2) or re.search(rf"\b({'|'.join(masks)})\b", result):
        raise ValueError("Unexpected lighting vote uses")
    addresses = SHADERS[shader]
    return rewrite_addresses(result, addresses) if addresses else result


def inputs(stage):
    if stage == Path(__file__).resolve().parents[1] or (stage / "target").exists():
        raise ValueError("Use a separate unbuilt Alpha 2 clone")
    manifest = (stage / "alpha2-expected.txt").read_text("ascii").splitlines()
    if len(manifest) != 76 or len(set(manifest)) != 76 or not (stage / ".git").is_dir():
        raise ValueError("Missing Alpha 2 stage")
    sources = {}
    for group, expected in ((TILED, ALPHA2), (UNTILED, UNTILED_ALPHA2)):
        digest = hashlib.sha256()
        for shader in group:
            path = stage / "shaders" / "replace-amd" / (shader + ".compute.hlsl")
            if path.resolve() != path or path.with_suffix(".dxil").name not in manifest:
                raise ValueError(f"Unexpected staged path {path}")
            data = path.read_bytes()
            digest.update(path.name.encode() + data)
            sources[path] = data.decode()
        if digest.hexdigest() != expected:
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
    ops["countbits"] = ir.count("; Countbits(")
    ops["wave_counts"] = ir.count("; WaveAllBitCount(")
    ops["wide"] = len(re.findall(r"^  %\d+ = (?:\w+ .+ to i64|\w+ (?:nuw |nsw )*i64 .+)$", ir, re.M))
    ops["branches"] = ir.count("br i1 ")
    return ops, len(re.findall(r"^  %\d+ = ", ir, re.M))


def check_delta(path, before, after, old, new):
    shader = path.name.split(".")[0]
    addresses = SHADERS[shader]
    extra = TRAVERSAL_READS.get(shader, 0)
    leaders, reads, votes = (1 + extra, 3 + extra, 3) if shader in TILED else (0, 0, 2)
    delta = {key: before[key] - after[key] for key in before.keys() | after.keys()
             if before[key] != after[key]}
    expected = {"waveActiveBallot": leaders + votes, "unaryBits.i32": leaders + votes,
                "countbits": votes, "wave_counts": -votes, "waveAllOp": -votes}
    if leaders:
        expected.update({"firstbitlow": leaders, "waveReadLaneAt.i32": reads, "waveReadLaneFirst.i32": -reads})
    if addresses:
        expected["wide"] = 6 * addresses
    if delta != expected or old - new != 3 * leaders + 2 * votes + 4 * addresses:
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
    for path, source in sources.items():
        with tempfile.TemporaryDirectory() as tmp:
            updates[path] = rewrite(source, path.name.split(".")[0])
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
