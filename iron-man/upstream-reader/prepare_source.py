"""Stage the pinned upstream decoded-model reader in Cargo's build directory."""
import argparse
import hashlib
from pathlib import Path
from urllib.request import urlopen

COMMIT = "8577dd196c24e49135ab8790611a69ed57ecb6da"
URL = f"https://raw.githubusercontent.com/0x000NULL/vicerpf/{COMMIT}/src/model.rs"
DIGEST = "3c8edc0d7b7d4ab78839d968181448a6d9521371010cb863225d8b6fa32471e5"
END = b"/// The vertex buffers of a decoded `.zvert` entry"
DIRECTORY = Path(__file__).resolve().parent


def prepare(data):
    if hashlib.sha256(data).hexdigest() != DIGEST:
        raise ValueError("Pinned src/model.rs SHA-256 mismatch")
    prefix, boundary, _ = data.partition(END)
    if not boundary or not prefix.rstrip().endswith(b"Ok(positions)\n}"):
        raise ValueError("Unexpected upstream parser boundary")
    attribution = f"// {URL}\n// MIT, Copyright (c) 2026 Ethan Aldrich. See UPSTREAM_LICENSE.txt.\n"
    return attribution.encode() + prefix


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, nargs="?", help="Local pinned src/model.rs")
    args = parser.parse_args()
    with (args.source.open("rb") if args.source else urlopen(URL, timeout=45)) as stream:
        module = prepare(stream.read(100_000))
    dst = DIRECTORY / "target" / "model_read_only.rs"
    dst.parent.mkdir(exist_ok=True)
    dst.write_bytes(module)
    print(f"Prepared {dst} from {COMMIT}")


if __name__ == "__main__":
    main()
