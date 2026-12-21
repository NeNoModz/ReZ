"""Stage embedded GLB source PNGs and material metadata for offline review."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import zlib

from check_prepared import Accessors
from inspect_suit import MAX_BYTES, read_document


def require(ok, message):
    if not ok:
        raise ValueError(message)


def lookup(items, index, label):
    require(type(index) is int and 0 <= index < len(items), f"Invalid {label} index")
    return items[index]


def png_metadata(data):
    """Inspect the PNG container without decompressing or converting pixels."""
    require(data.startswith(b"\x89PNG\r\n\x1a\n"), "Expected PNG signature")
    at = 8
    pixels = False
    while at + 12 <= len(data):
        size, kind = struct.unpack_from(">I4s", data, at)
        end = at + 8 + size
        require(end + 4 <= len(data), "Truncated PNG chunk")
        crc, = struct.unpack_from(">I", data, end)
        require(zlib.crc32(memoryview(data)[at+4:end]) == crc, "PNG chunk CRC mismatch")
        if at == 8:
            require(kind == b"IHDR" and size == 13, "Invalid PNG header")
            w, h, depth, color, compression, filtering, interlace = struct.unpack_from(
                ">IIBBBBB", data, at+8)
            require(1 <= w <= 8192 and 1 <= h <= 8192 and depth == 8 and color in (2, 6)
                    and compression == filtering == 0 and interlace in (0, 1),
                    "Expected RGB8/RGBA8 PNG, maximum dimension 8192")
        elif kind == b"IDAT":
            pixels |= size > 0
        elif kind == b"IEND":
            require(pixels and not size and end+4 == len(data), "Incomplete PNG")
            return dict(width=w, height=h, format="RGB8" if color == 2 else "RGBA8")
        elif kind == b"IHDR":
            raise ValueError("Duplicate PNG header")
        at = end+4
    raise ValueError("Missing PNG end")


def stage(glb, output):
    glb, output = Path(glb), Path(output)
    require(not output.exists() and not output.is_symlink(), "Use a fresh output directory")
    doc, binary_size, _, digest = read_document(glb)
    require(binary_size and doc.get("asset", {}).get("version") == "2.0", "Expected binary glTF 2")
    buffers = doc.get("buffers", [])
    require(len(buffers) == 1 and "uri" not in buffers[0], "Only embedded buffers are supported")
    limit = buffers[0].get("byteLength")
    require(type(limit) is int and 0 < limit <= binary_size <= limit + 3, "Invalid BIN length")
    base, _ = Accessors(glb, doc).binary
    images, files, unique = [], {}, {}
    total = 0
    with glb.open("rb") as stream:
        for i, image in enumerate(doc.get("images", [])):
            require("uri" not in image and image.get("mimeType") == "image/png",
                    "Only embedded image/png views are supported")
            view = lookup(doc.get("bufferViews", []), image.get("bufferView"), "image view")
            offset, size = view.get("byteOffset", 0), view.get("byteLength")
            require(type(view.get("buffer")) is int and view["buffer"] == 0 and "byteStride" not in view
                    and type(offset) is int and type(size) is int and offset >= 0 and size > 0
                    and offset + size <= limit, "Invalid embedded image view")
            total += size
            require(total <= MAX_BYTES, "Image views exceed intake limit")
            stream.seek(base+offset)
            data = stream.read(size)
            require(len(data) == size, "Truncated image")
            sha = hashlib.sha256(data).hexdigest()
            if sha not in unique:
                name = f"image-{i:02d}-{sha[:16]}.png"
                files[name] = data
                unique[sha] = dict(file=name, sha256=sha, byte_length=size, **png_metadata(data))
            images.append(dict(index=i, name=image.get("name"), **unique[sha]))
        stream.seek(0)
        require(hashlib.file_digest(stream, "sha256").hexdigest() == digest, "Input changed during intake")
    require(images, "No embedded PNGs")
    materials, textures, samplers = (doc.get(k, []) for k in ("materials", "textures", "samplers"))
    for texture in textures:
        lookup(images, texture.get("source"), "source image")
        if "sampler" in texture:
            lookup(samplers, texture["sampler"], "sampler")
    uses, warnings = [], []
    policies = {sha: set() for sha in unique}
    for i, material in enumerate(materials):
        pbr = material.get("pbrMetallicRoughness", {})
        for block, role, policy in ((pbr, "baseColor", "sRGB"), (pbr, "metallicRoughness", "linear"),
                                    (material, "normal", "linear"), (material, "occlusion", "linear"),
                                    (material, "emissive", "sRGB")):
            key = role+"Texture"
            if key not in block:
                continue
            texture_index = block[key].get("index")
            source = lookup(textures, texture_index, "texture")["source"]
            image = images[source]
            policies[image["sha256"]].add(policy)
            uses.append(dict(material=i, role=role, color_space=policy, texture=texture_index,
                             image=source, file=image["file"]))
    for sha, choices in policies.items():
        if len(choices) > 1:
            warnings.append(f"{unique[sha]['file']} has both sRGB and linear uses. Keep roles separate.")
    report = dict(game_ready=False, native_textures_written=False, source_glb_sha256=digest,
                  materials=materials, textures=textures, samplers=samplers, images=images,
                  unique_images=len(files), uses=uses, warnings=warnings)
    encoded = json.dumps(report, indent=2, allow_nan=False) + "\n"
    output.mkdir(parents=True, exist_ok=False)
    for name, data in files.items():
        with (output/name).open("xb") as dest:
            dest.write(data)
    with (output/"manifest.json").open("x", encoding="utf-8") as dest:
        dest.write(encoded)
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("glb", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    result = stage(args.glb, args.output)
    print(json.dumps(dict(source_glb_sha256=result["source_glb_sha256"], images=result["unique_images"],
                          materials=len(result["materials"]), uses=len(result["uses"]),
                          warnings=result["warnings"], game_ready=False, native_textures_written=False)))
