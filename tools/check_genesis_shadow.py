"""Check temporal sample order in both Genesis II shader sets against Genesis I."""
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
BASE = "5e8c5d538fc3ee55f5f28a5e73653e9aa061f55b4464e98e61d72a7d031dfaab"


def sample_math(original):
    """Replace only the two indexed sample reads. Other constants share the same table."""
    table = re.search(r"static const uint (_\d+)\[(\d\d)\] = \{ (.*?) \}", original)
    if not table:
        return original
    name, size, data = table.groups()
    values = [int(x) for x in re.findall(r"(\d+)u", data)]
    n = next(i for i, x in enumerate(values) if x > 3) // 2
    x, y = {
        2: ("0u", "i"),
        4: ("i & 1u", "(i ^ (i >> 1u)) & 1u"),
        8: ("(i >> 1u) & 1u", "((i & 1u) << 1u) | (((i >> 1u) ^ (i >> 2u)) & 1u)"),
    }[n]
    address = re.search(r"uint (_\d+) = \((\(\du & _\d+\)|_\d+) << 3u\) \+ (\d+)u;", original)
    var, index, base = address.groups()
    source = original
    for offset, expr in ((var, x), (f"({var} + 4u)", y)):
        rhs = re.escape(f"({offset} - {base}u) >> 2u;")
        definition = re.search(r"^ +uint (_\d+) = " + rhs + r"\n", source, re.M)
        k = definition[1]
        limit = int(size) - 1
        read = f"{name}[({k} > {limit}u) ? {limit}u : {k}]"
        assert source.count(read) == 1
        source = source.replace(definition[0], "").replace(read, "(" + expr.replace("i", "shadowSample") + ")")
    return source.replace(address[0], f"// Preserve the original {n}-sample temporal order.\n        uint shadowSample = {index};")


def check(path):
    original = subprocess.check_output(
        ["git", "show", f"{BASE}:{path.relative_to(ROOT).as_posix()}"], cwd=ROOT
    ).decode()
    assert original == path.read_text(encoding="utf-8")
    source = sample_math(original)
    table = re.search(r"static const uint (_\d+)\[(\d\d)\] = \{ (.*?) \}", original)
    if not table:
        assert "shadowSample" not in source
        return 0
    assert table[0] in source
    name, size, data = table.groups()
    values = [int(x) for x in re.findall(r"(\d+)u", data)]
    n = next(i for i, x in enumerate(values) if x > 3) // 2
    assert n in (2, 4, 8)
    # Resolve the original byte address and its two word indexes.
    address = re.search(r"uint (_\d+) = \((\(\du & _\d+\)|_\d+) << 3u\) \+ (\d+)u;", original)
    var, index, base = address.groups()
    assert f"uint shadowSample = {index};" in source
    assert index.startswith(f"({n-1}u & ") or f"uint {index} = {n-1}u & " in source
    assert original.count(name + "[") == source.count(name + "[") + 2
    for axis, offset in enumerate((var, f"({var} + 4u)")):
        rhs = re.escape(f"({offset} - {base}u) >> 2u;")
        k = re.search(r"uint (_\d+) = " + rhs, original)[1]
        limit = int(size) - 1
        read = re.escape(f"{name}[({k} > {limit}u) ? {limit}u : {k}]")
        lhs, tail = re.search(r"(uint _\d+ = )" + read + r"([^;]*;)", original).groups()
        expr = re.search(re.escape(lhs) + r"([^;]+?)" + re.escape(tail), source)[1]
        # Only allow unsigned literals, the bounded index and bit operations.
        expr = expr.replace("shadowSample", "i").replace("u", "")
        assert re.fullmatch(r"[i0-9 ()&|^<>]+", expr)
        for i in range(n):
            actual = eval(expr, {"__builtins__": {}}, {"i": i})
            assert actual == values[2*i+axis], (path, axis, i, actual)
    return n


if __name__ == "__main__":
    for folder in ("replace", "replace-amd"):
        paths = [p for p in (ROOT / "shaders" / folder).glob("*.compute.hlsl")
                 if "RTShadowTrace" in p.read_text(encoding="utf-8")]
        counts = [check(p) for p in paths]
        assert sorted(counts) == [0]*8 + [2]*4 + [4]*4 + [8]*4
        print(folder, sum(counts), "positions verified")
