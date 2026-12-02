#!/usr/bin/env python3
"""Rebuild the embedded bitmap data from the Aseprite exports (requires Pillow)."""

import json
import struct
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "gfx"
TARGET = ROOT / "src/render/assets"


def verify_alpha(image):
    if set(image.getchannel("A").getdata()) - {0, 255}:
        raise ValueError("This renderer requires binary transparency")


def pack(image):
    pixels = list(image.getdata())
    palette = dict.fromkeys(pixels)
    if len(palette) > 255:
        raise ValueError("This renderer supports up to 255 colors per asset")
    indices = {pixel: index for index, pixel in enumerate(palette)}
    return (struct.pack("<HHB", image.width, image.height, len(palette))
            + bytes(channel for pixel in palette for channel in pixel)
            + bytes(indices[pixel] for pixel in pixels))


def main():
    with (SOURCE / "icones_workspace.json").open() as stream:
        metadata = json.load(stream)
    sheet = Image.open(SOURCE / metadata["meta"]["image"]).convert("RGBA")
    tags = {tag["name"]: tag for tag in metadata["meta"]["frameTags"]}
    if "xlr_fem_on" not in tags:
        tags["xlr_fem_on"] = tags["xl_fem_on"]
    order = (
        "xlr_fem_off", "xlr_fem_on",
        "xlr_mal_off", "xlr_mal_on",
        "ts_off", "ts_on",
        "trs_off", "trs_on",
        "rca_off", "rca_on",
    )
    first = metadata["frames"][tags[order[0]]["from"]]["frame"]
    size = first["w"]
    if size <= 0 or first["h"] != size:
        raise ValueError("Expected square connector frames")
    atlas = Image.new("RGBA", (len(order) * size, size))
    for index, name in enumerate(order):
        tag = tags[name]
        frame = metadata["frames"][tag["from"]]
        bounds = frame["frame"]
        if (tag["from"] != tag["to"] or frame["rotated"] or frame["trimmed"]
                or (bounds["w"], bounds["h"]) != (size, size)):
            raise ValueError(f"{name} must be one untrimmed {size} × {size} frame")
        x, y = bounds["x"], bounds["y"]
        if not (0 <= x <= sheet.width - size and 0 <= y <= sheet.height - size):
            raise ValueError(f"{name} is outside the sprite sheet")
        atlas.paste(sheet.crop((x, y, x + size, y + size)), (index * size, 0))
    logo = Image.open(SOURCE / "logo_wirebay.png").convert("RGBA")
    if logo.size != (128, 51):
        raise ValueError("Expected a 128 × 51 logo")
    TARGET.mkdir(parents=True, exist_ok=True)
    for bitmap, name in ((atlas, "connectors"), (logo, "logo")):
        verify_alpha(bitmap)
        (TARGET / f"{name}.rgba-indexed").write_bytes(pack(bitmap))


if __name__ == "__main__":
    main()
