"""Transfer an exact Linux-validated shader set into a disposable Windows build tree."""
import argparse
import hashlib
from pathlib import Path

from genesis_iii_rdna import SHADERS, inputs, rewrite


def digest(sources):
    h = hashlib.sha256()
    for p, data in sources.items():
        h.update(p.name.encode("ascii"))
        h.update(data)
    return h.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path)
    parser.add_argument("--validated", help="Digest of the DXC + DXV checked Linux outputs")
    args = parser.parse_args()
    stage = args.stage.resolve()
    if args.validated is None:
        folder = stage / "shaders" / "replace-amd"
        names = [folder / (key + ".compute.hlsl") for key in SHADERS]
        print(digest({p: p.read_bytes() for p in names}))
        return
    changes = {p: rewrite(text, p.name.split(".")[0]).encode("utf-8") for p, text in inputs(stage).items()}
    if digest(changes) != args.validated:
        raise ValueError("Generated shaders differ from the validated set")
    for path, data in changes.items():
        path.write_bytes(data)
    print(f"Verified and staged {len(changes)} Genesis III shaders")


if __name__ == "__main__":
    main()
