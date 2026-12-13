#!/usr/bin/env python3
"""Seed the editable 512x512 Wirebay atlas with attributed Aseprite parts.

Run ONCE to replace the editable atlas. Subsequent art edits should be made
in wirebay.aseprite; export PNG, then run export.py. Do not use this script
to regenerate/overwrite user artwork after handoff.
"""
import json
import struct
import sys
import zlib
from pathlib import Path
from PIL import Image, ImageDraw

HERE = Path(__file__).parent
SOURCE = HERE.parent / "aseprite"
SIZE = 512
IDS = {
    "window": "frame.window",
    "button_normal": "button.normal",
    "button_hot": "button.hover",
    "button_selected": "button.selected",
    "sunken_normal": "field.normal",
    "tab_normal": "tab.normal",
    "tab_active": "tab.active",
    "scrollbar_bg": "scrollbar.track",
    "scrollbar_thumb": "scrollbar.thumb",
    "check_normal": "check.normal",
    "check_selected": "check.selected",
    "icon_search": "icon.search",
    "icon_arrow_down": "icon.arrow_down",
    "window_close_icon": "icon.close",
}

def chunk(kind, data):
    return struct.pack("<IH", len(data) + 6, kind) + data

def text(value):
    raw = value.encode("utf-8")
    return struct.pack("<H", len(raw)) + raw

def aseprite(image, sprites):
    # Official ASE file format: RGBA header, one named layer, compressed cel,
    # and named slices with pivot and optional nine-patch center.
    # layer flags, type, child level, default W/H, blend, opacity, reserved
    layer = struct.pack("<6HB3x", 3, 0, 0, 0, 0, 0, 255) + text("Wirebay GFX")
    cel = struct.pack("<HhhBHh5xHH", 0, 0, 0, 255, 2, 0, SIZE, SIZE) + zlib.compress(image.tobytes())
    chunks = [chunk(0x2004, layer), chunk(0x2005, cel)]
    for name, part in sprites.items():
        w = part["w"] if "w" in part else sum(part[k] for k in ("w1", "w2", "w3"))
        h = part["h"] if "h" in part else sum(part[k] for k in ("h1", "h2", "h3"))
        is_nine = "w1" in part
        flags = int(is_nine) | 2
        data = struct.pack("<III", 1, flags, 0) + text(name)
        data += struct.pack("<IiiII", 0, part["x"], part["y"], w, h)
        if is_nine:
            data += struct.pack("<iiII", part["w1"], part["h1"], part["w2"], part["h2"])
        data += struct.pack("<ii", part.get("pivot_x", 0), part.get("pivot_y", 0))
        chunks.append(chunk(0x2022, data))
    payload = b"".join(chunks)
    frame = struct.pack("<IHHH2xI", len(payload) + 16, 0xf1fa, len(chunks), 100, len(chunks)) + payload
    header = bytearray(128)
    struct.pack_into("<I5HIH", header, 0, 128 + len(frame), 0xa5e0, 1, SIZE, SIZE, 32, 1, 100)
    header[34:36] = b"\1\1"
    return bytes(header) + frame

def main():
    if (HERE / "wirebay.aseprite").exists() and "--replace-seed" not in sys.argv:
        raise SystemExit("Editable source exists; refusing to replace it (use --replace-seed explicitly)")
    canvas = Image.new("RGBA", (SIZE, SIZE))
    canvas.paste(Image.open(SOURCE / "sheet.png").convert("RGBA"), (0, 0))
    original = json.loads((SOURCE / "parts.json").read_text())
    sprites = {new: original[old] for old, new in IDS.items()}
    draw = ImageDraw.Draw(canvas)
    # Provisional connector / plug / status sprites: not included in the
    # Aseprite UI theme. They are replaceable by user art at stable IDs.
    for x, name in [(320, "port.trs"), (340, "plug.trs")]:
        draw.ellipse((x+1, 1, x+14, 14), fill="#1b303a", outline="#b1c2c8", width=2)
        draw.ellipse((x+5, 5, x+10, 10), fill="#547078")
        sprites[name] = dict(x=x, y=0, w=16, h=16, pivot_x=8, pivot_y=8)
    draw.ellipse((362, 4, 369, 11), fill="#b1c2c8")
    sprites["status.signal"] = dict(x=358, y=0, w=16, h=16, pivot_x=8, pivot_y=8)
    # Neutral placeholders for the remaining reusable UI families. These
    # sprites can be redrawn independently without changing widget coordinates.
    for x, name in [(380, "button.pressed"), (400, "button.disabled"),
                    (420, "field.focused")]:
        draw.rectangle((x, 0, x+13, 15), fill="#314750", outline="#9cafb5")
        draw.rectangle((x+4, 4, x+9, 9), fill="#738d96")
        sprites[name] = dict(x=x, y=0, w1=4, w2=6, w3=4,
                             h1=4, h2=6, h3=6, pivot_x=0, pivot_y=0)
    draw.line((442, 0, 442, 11, 445, 8, 449, 13, 451, 12, 447, 7, 452, 7, 442, 0),
              fill="#d2dee0", width=1)
    sprites["cursor.pointer"] = dict(x=440, y=0, w=16, h=16, pivot_x=2, pivot_y=0)
    draw.rectangle((460, 3, 463, 6), fill="#a5bdc4")
    sprites["indicator.occupied"] = dict(x=456, y=0, w=12, h=12, pivot_x=6, pivot_y=6)
    for i in range(3):
        draw.rectangle((479, 3+i*4, 486, 3+i*4), fill="#91aab2")
    sprites["decoration.grip"] = dict(x=476, y=0, w=12, h=16, pivot_x=0, pivot_y=0)
    canvas.save(HERE / "wirebay.png")
    (HERE / "wirebay.json").write_text(json.dumps(sprites, indent=2) + "\n")
    (HERE / "wirebay.aseprite").write_bytes(aseprite(canvas, sprites))
    print("Seeded 512x512 Wirebay atlas and named Aseprite source")

if __name__ == "__main__":
    main()
