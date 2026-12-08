#!/usr/bin/env python3
"""Regenerate the Pangyi assets from the canonical SVG using Inkscape and Pillow."""

from __future__ import annotations

import argparse
from io import BytesIO
from pathlib import Path
import struct
import subprocess
import tempfile
import xml.etree.ElementTree as ET

from PIL import Image, ImageDraw, ImageFont

ICO_SIZES = (16, 20, 24, 32, 48, 64, 128, 256)
PNG_SIZES = (128, 256, 512, 1024)
NAMESPACE = "http://www.w3.org/2000/svg"
ET.register_namespace("", NAMESPACE)


def render(svg, size: int, staging: Path) -> Image.Image:
    source = staging / "frame.svg"
    target = staging / "frame.png"
    svg.write(source, encoding="utf-8")
    subprocess.run(
        [
            "inkscape", str(source), f"--export-width={size}",
            f"--export-height={size}", f"--export-filename={target}",
        ],
        check=True, stdout=subprocess.DEVNULL,
    )
    with Image.open(target) as image:
        if image.size != (size, size):
            raise ValueError(f"Unexpected frame size: {image.size}")
        return image.convert("RGBA")


def clean_edge(image: Image.Image, background: str) -> Image.Image:
    # Only the outer beige silhouette is translucent. Keep the coverage values
    # and remove RGB rounding from the renderer's premultiplied edge pixels.
    alpha = image.getchannel("A")
    fringe = alpha.point(lambda value: 255 if 0 < value < 255 else 0)
    color = image.convert("RGB")
    color.paste(background, (0, 0, *image.size), fringe)
    color.putalpha(alpha)
    return color


def write_ico(path: Path, images: dict[int, Image.Image]) -> None:
    entries, payload = bytearray(), bytearray()
    position = 6 + 16 * len(images)
    for size, image in sorted(images.items()):
        frame = BytesIO()
        if size == 256:
            image.save(frame, format="PNG", optimize=True)
            data = frame.getvalue()
        else:
            image.save(frame, format="ICO", sizes=[(size, size)], bitmap_format="bmp")
            data = frame.getvalue()[22:]  # Strip the single-frame ICO directory.
        dimension = size % 256
        entries += struct.pack("<BBBBHHII", dimension, dimension, 0, 0, 1, 32, len(data), position)
        payload += data
        position += len(data)
    path.write_bytes(struct.pack("<HHH", 0, 1, len(images)) + entries + payload)


def outline(svg_path: Path, color: str):
    tree = ET.parse(svg_path)
    root = tree.getroot()
    root.remove(root.find(f"{{{NAMESPACE}}}rect[@id='background']"))
    for mark in root.findall(f"{{{NAMESPACE}}}path"):
        mark.attrib.update(fill="none", stroke=color, **{"stroke-width": "64", "stroke-linejoin": "round"})
    root.set("viewBox", "98 98 1058 1058")
    return tree


def preview(out, icons, dark, light, font, ink):
    sheet = Image.new("RGB", (1100, 520), "#EFEAE5")
    draw = ImageDraw.Draw(sheet)
    label = ImageFont.load_default(size=20)
    for index, (size, image) in enumerate(icons.items()):
        col, row = index % 4, index // 4
        x, y = 24 + col * 268, 18 + row * 240
        draw.rounded_rectangle((x, y, x + 248, y + 218), radius=16, fill="white")
        draw.text((x + 16, y + 11), f"{size} px", fill=ink, font=label)
        # Magnify actual 16/20 px frames without resampling their pixels.
        zoom = min(8, 136 // size)
        shown = image.resize((size * zoom,) * 2, Image.Resampling.NEAREST) if zoom > 1 else image
        if size > 128:
            shown = image.resize((128, 128), Image.Resampling.LANCZOS)
        sheet.paste(shown, (x + (248 - shown.width) // 2, y + 35), shown)
        for offset, frame, background in [(0, dark, "#EEEEEE"), (110, light, "#292727")]:
            x2 = x + 18 + offset
            draw.rectangle((x2, y + 179, x2 + 96, y + 204), fill=background)
            shown = frame[size]
            if size > 24:
                shown = shown.resize((24, 24), Image.Resampling.LANCZOS)
            sheet.paste(shown, (x2 + (96 - shown.width) // 2, y + 180), shown)
    sheet.save(out / "size-preview.png", optimize=True)

    social = Image.new("RGB", (1280, 640), "#FFFAF5")
    social.paste(icons[256], (116, 192), icons[256])
    name = ImageFont.truetype(font, 100, index=2)
    ImageDraw.Draw(social).text((432, 316), "旁译 Pangyi", font=name, fill=ink, anchor="lm")
    social.save(out / "social-preview.png", optimize=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--font", default="/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
                        help="Path to Noto Sans CJK Bold TTC (SC face)")
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[1] / "assets" / "brand"
    svg = out / "icon.svg"
    master = ET.parse(svg)
    ink = master.getroot().find(f"{{{NAMESPACE}}}path[@id='mark-dark']").get("fill")
    background = master.getroot().find(f"{{{NAMESPACE}}}rect[@id='background']").get("fill")
    icons, dark, light = {}, {}, {}
    with tempfile.TemporaryDirectory() as directory:
        staging = Path(directory)
        for size in sorted(set(ICO_SIZES + PNG_SIZES)):
            image = clean_edge(render(master, size, staging), background)
            if size in PNG_SIZES:
                image.save(out / f"icon-{size}.png", optimize=True)
            if size in ICO_SIZES:
                icons[size] = image
        for frames, color, name in [(dark, ink, "dark"), (light, "#FFFFFF", "light")]:
            tray = outline(svg, color)
            for size in ICO_SIZES:
                frames[size] = render(tray, size, staging)
            write_ico(out / f"tray-{name}.ico", frames)
        write_ico(out / "pangyi.ico", icons)
        preview(out, icons, dark, light, args.font, ink)


if __name__ == "__main__":
    main()
