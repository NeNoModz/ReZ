"""Regenerate the Windows icons, overlay pixels, and watermark from rez-logo.svg.

Requires Inkscape and Pillow. The launcher and engine builds use the generated
assets and do not need these tools.
"""
import base64
import io
import json
import struct
import subprocess
import tempfile
import xml.etree.ElementTree as ET
from copy import deepcopy
from pathlib import Path

from PIL import Image

BRANDING = Path(__file__).resolve().parent
UI = BRANDING.parent / "ui"
SOURCE = UI / "rez-logo.svg"
NS = "{http://www.w3.org/2000/svg}"
ET.register_namespace("", NS[1:-1])


def render(size: int, temporary: Path) -> Image.Image:
    path = temporary / f"rez-{size}.png"
    subprocess.run(
        ["inkscape", str(SOURCE), f"--export-width={size}",
         f"--export-height={size}", f"--export-filename={path}"],
        check=True,
    )
    with Image.open(path) as image:
        return image.convert("RGBA")


def icon_payload(image: Image.Image, size: int) -> bytes:
    if size >= 64:
        png = io.BytesIO()
        image.save(png, format="PNG", optimize=True)
        return png.getvalue()
    # The smaller Windows entries use a 32-bit DIB plus its 1-bit AND mask.
    flipped = image.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    stride = ((size + 31) // 32) * 4
    mask = bytearray(stride * size)
    alpha = flipped.getchannel("A").tobytes()
    for row in range(size):
        for column in range(size):
            if alpha[row * size + column] == 0:
                mask[row * stride + column // 8] |= 0x80 >> (column % 8)
    pixels = flipped.tobytes("raw", "BGRA")
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, len(pixels), 0, 0, 0, 0)
    return header + pixels + mask


def main() -> None:
    source = ET.parse(SOURCE).getroot()
    watermark = ET.Element(NS + "svg", {"viewBox": "0 0 50 42"})
    watermark.append(deepcopy(source.find(f".//{NS}clipPath[@id='horizon']")))
    mark = deepcopy(source.find(f".//{NS}g[@id='monogram']"))
    mark.set("transform", "translate(-8 -12)")
    mark.set("fill", "#FFFFFF")
    watermark.append(mark)
    ET.indent(watermark, space="  ")
    (UI / "rez-watermark.svg").write_text(ET.tostring(watermark, encoding="unicode") + "\n", encoding="utf-8")

    sizes = (16, 20, 24, 32, 36, 40, 48, 64, 128, 256)
    entries = bytearray(struct.pack("<HHH", 0, 1, len(sizes)))
    offset = 6 + 16 * len(sizes)
    payloads = bytearray()
    with tempfile.TemporaryDirectory(dir=BRANDING) as name:
        temporary = Path(name)
        original = render(768, temporary)
        for size in sizes:
            image = original.resize((size, size), Image.Resampling.LANCZOS)
            if size == 64:
                (BRANDING / "rez-logo.rgba").write_bytes(image.tobytes())
            payload = icon_payload(image, size)
            edge = size % 256
            entries.extend(struct.pack("<BBBBHHII", edge, edge, 0, 0, 1, 32, len(payload), offset))
            payloads.extend(payload)
            offset += len(payload)
    (BRANDING / "logo-ico.json").write_text(json.dumps(base64.b64encode(entries + payloads).decode("ascii")) + "\n", encoding="ascii")


if __name__ == "__main__":
    main()
