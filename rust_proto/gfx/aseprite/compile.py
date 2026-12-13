#!/usr/bin/env python3
"""Export the official dark PNG to raw RGBA and only the parts used by P0.

Requires Pillow at asset authoring time only; the Rust binary has no PNG/XML
decoder. Coordinates and nine-slice bands remain exactly those of theme.xml.
"""
import json
import xml.etree.ElementTree as ET
from pathlib import Path
from PIL import Image

base = Path(__file__).parent
image = Image.open(base / "sheet.png").convert("RGBA")
assert image.size == (304, 304)
(base / "sheet.rgba").write_bytes(image.tobytes())
ids = [
    "window", "button_normal", "button_hot", "button_selected",
    "sunken_normal", "tab_normal", "tab_active", "scrollbar_bg",
    "scrollbar_thumb", "check_normal", "check_selected",
    "icon_search", "icon_arrow_down", "window_close_icon",
]
parts = {p.attrib["id"]: {k: int(v) for k, v in p.attrib.items() if k != "id"}
         for p in ET.parse(base / "theme.xml").iter("part")
         if p.attrib["id"] in ids}
assert set(parts) == set(ids)
(base / "parts.json").write_text(json.dumps(parts, indent=2) + "\n")
print("Aseprite dark atlas:", image.size, "parts:", len(parts))
