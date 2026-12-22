"""Make offline, top-down BGRA8 sidecars from a binary glTF 2 suit.

Only the albedo list is ready to be considered for OpenSix kit registration.
The other roles use glTF semantics, not a claimed GTA material-channel mapping.
OpenSix registry colour packing follows Gta6ModelPort.Average (MIT, 0c3b4f98).
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import tempfile

import numpy as np
from PIL import Image

from stage_native_materials import stage as stage_png, require, lookup


def scalar(value, label, low=0, high=1):
    require(type(value) in (int, float) and low <= value <= high, f"Invalid {label}")
    return float(value)


def vector(value, size, label):
    require(isinstance(value, list) and len(value) == size, f"Invalid {label}")
    return np.array([scalar(x, label) for x in value], dtype=np.float32)


def srgb_to_linear(c):
    return np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)


def linear_to_srgb(c):
    return np.where(c <= .0031308, 12.92 * c, 1.055 * np.maximum(0, c) ** (1/2.4) - .055)


def encode(values):
    return np.floor(np.clip(values, 0, 1) * 255 + .5).astype(np.uint8)


def bake_rgba(pixels, material, role):
    """Return top-down RGBA, baking glTF factors with the correct colour space."""
    rgba = np.array(pixels, dtype=np.float32) / 255
    pbr = material.get("pbrMetallicRoughness", {})
    if role == "albedo":
        factor = vector(pbr.get("baseColorFactor", [1, 1, 1, 1]), 4, "baseColorFactor")
        rgba[..., :3] = linear_to_srgb(srgb_to_linear(rgba[..., :3]) * factor[:3])
        rgba[..., 3] *= factor[3]
        mode = material.get("alphaMode", "OPAQUE")
        if mode == "OPAQUE":
            rgba[..., 3] = 1
        elif mode == "MASK":
            rgba[..., 3] = rgba[..., 3] >= scalar(material.get("alphaCutoff", .5), "alphaCutoff")
        else:
            require(mode == "BLEND", "Invalid alphaMode")
    elif role == "normal":
        normal = rgba[..., :3] * 2 - 1
        # glTF normal scale modifies X and Y before normalization; no green flip.
        scale = scalar(material.get("normalTexture", {}).get("scale", 1), "normal scale", 0, 1000)
        if scale != 1:
            normal[..., :2] *= scale
            length = np.linalg.norm(normal, axis=-1, keepdims=True)
            normal = np.divide(normal, length, out=np.zeros_like(normal), where=length > 0)
            normal[..., 2] = np.where(length[..., 0] > 0, normal[..., 2], 1)
            rgba[..., :3] = normal * .5 + .5
        rgba[..., 3] = 1
    elif role == "metallicRoughness":
        rgba[..., 0] = 0  # unused red is not assumed to be AO
        rgba[..., 1] *= scalar(pbr.get("roughnessFactor", 1), "roughnessFactor")
        rgba[..., 2] *= scalar(pbr.get("metallicFactor", 1), "metallicFactor")
        rgba[..., 3] = 1
    elif role == "emissive":
        factor = vector(material.get("emissiveFactor", [0, 0, 0]), 3, "emissiveFactor")
        strength = scalar(material.get("extensions", {}).get("KHR_materials_emissive_strength", {})
                          .get("emissiveStrength", 1), "emissiveStrength", 0, 100000)
        rgba[..., :3] = linear_to_srgb(np.clip(srgb_to_linear(rgba[..., :3]) * factor * strength, 0, 1))
        rgba[..., 3] = 1
    else:
        raise ValueError(f"Unknown role: {role}")
    return encode(rgba)


def bgra_bytes(rgba):
    return np.ascontiguousarray(rgba[..., [2, 1, 0, 3]]).tobytes()


def registry_colour(rgba, normal=False):
    if normal:
        return 0xffff8080
    r, g, b = [int(x) for x in (rgba[..., :3].sum(axis=(0, 1), dtype=np.uint64) //
                                (rgba.shape[0] * rgba.shape[1]))]
    return 0xff000000 | b << 16 | g << 8 | r


def slug(value):
    return re.sub(r"[^a-z0-9_]+", "_", value.lower()).strip("_")


def stage(glb, output, max_size=2048, archive="metapeds_s", prefix="rez_mk85"):
    output = Path(output)
    require(not output.exists() and not output.is_symlink(), "Use a fresh output directory")
    require(type(max_size) is int and 1 <= max_size <= 8192, "Invalid max_size")
    require(slug(prefix) == prefix and prefix and slug(archive) == archive and archive, "Invalid prefix/archive")
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp)/"embedded"
        manifest = stage_png(glb, src)
        output.mkdir(parents=True, exist_ok=False)
        (output/"textures").mkdir()
        result = dict(format=1, source_glb_sha256=manifest["source_glb_sha256"], game_ready=False,
                      materials=[], textures=[], review_textures=[], warnings=[])
        used_names = set()
        for i, material in enumerate(manifest["materials"]):
            name = material.get("name", f"material_{i}")
            stem = f"{prefix}_{slug(name) or 'material'}"
            if stem in used_names:
                stem += f"_{i}"
            used_names.add(stem)
            pbr = material.get("pbrMetallicRoughness", {})
            roles = {}
            for role, block, key in (("albedo", pbr, "baseColorTexture"),
                                     ("normal", material, "normalTexture"),
                                     ("metallicRoughness", pbr, "metallicRoughnessTexture"),
                                     ("emissive", material, "emissiveTexture")):
                ref = block.get(key)
                if ref is None:
                    if role == "normal" or (role == "emissive" and not any(material.get("emissiveFactor", [0]*3))):
                        continue
                    pixels = np.full((1, 1, 4), 255, dtype=np.uint8)
                else:
                    require(ref.get("texCoord", 0) == 0 and not ref.get("extensions"),
                            "Only TEXCOORD_0 without a texture transform is supported")
                    tex = lookup(manifest["textures"], ref["index"], "texture")
                    image = lookup(manifest["images"], tex["source"], "source image")
                    with Image.open(src/image["file"]) as im:
                        im = im.convert("RGBA")
                        im.thumbnail((max_size, max_size), Image.Resampling.LANCZOS)
                        pixels = np.asarray(im)
                rgba = bake_rgba(pixels, material, role)
                h, w = rgba.shape[:2]
                texture_name = f"{stem}_{role.lower()}"
                file = f"textures/{texture_name}.bgra"
                data = bgra_bytes(rgba)
                with (output/file).open("xb") as dest:
                    dest.write(data)
                record = dict(name=texture_name, file=file, width=w, height=h,
                              normal=role == "normal", colour=registry_colour(rgba, role == "normal"),
                              archive=archive)
                if role == "albedo":
                    result["textures"].append(record)
                else:
                    result["review_textures"].append(dict(**record, role=role))
                roles[role] = dict(**record, sha256=hashlib.sha256(data).hexdigest(),
                                   color_space="sRGB" if role in ("albedo", "emissive") else "linear")
            result["materials"].append(dict(index=i, name=name, roles=roles, source=material))
        result["warnings"] = [
            "Albedo sidecars use source material UVs. Multiple materials on one native part require an atlas or other verified shader mapping.",
            "Normal and PBR review textures are not declared as native kit inputs. MetallicRoughness uses glTF G=roughness, B=metallic; no GTA mapping is asserted.",
            "Emissive maps are not proof of in-game glow or shader compatibility. Alpha MASK is baked; an opaque native shader must omit/cut out transparent geometry separately.",
        ]
        (output/"texture-manifest.json").write_text(json.dumps(result, indent=2, allow_nan=False)+"\n")
        return result


def validate(output, manifest):
    """Check byte lengths and SHA-256 of every declared sidecar."""
    output = Path(output)
    for material in manifest["materials"]:
        for record in material["roles"].values():
            file = output/record["file"]
            require(file.stat().st_size == record["width"] * record["height"] * 4, f"Length mismatch: {file}")
            with file.open("rb") as handle:
                require(hashlib.file_digest(handle, "sha256").hexdigest() == record["sha256"], f"Digest mismatch: {file}")
    return True


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("glb", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--max-size", type=int, default=2048)
    args = parser.parse_args()
    report = stage(args.glb, args.output, args.max_size)
    validate(args.output, report)
    print(json.dumps(dict(materials=len(report["materials"]), albedos=len(report["textures"]),
                          review_textures=len(report["review_textures"]), source_glb_sha256=report["source_glb_sha256"])))
