#!/usr/bin/env python3
"""Offline BDF/HEX -> complete, sorted Unicode tables (no runtime parser).

Record = codepoint u32 LE, advance u8, xoff i8, yoff i8,
width u8, height u8, sixteen rows u16 LE, LSB at left (41 bytes).
The bbox is positioned relative to the native baseline; no synthetic scaling.
"""
from pathlib import Path

DIR = Path(__file__).parent
RECORD_SIZE = 41


def bdf(path):
    rows = {}
    glyph = {}
    in_bitmap = False
    for line in path.read_text().splitlines():
        if line.startswith("STARTCHAR "):
            glyph = {"pixels": []}
        elif line.startswith("ENCODING "):
            glyph["code"] = int(line.split()[1])
        elif line.startswith("DWIDTH "):
            glyph["advance"] = int(line.split()[1])
        elif line.startswith("BBX "):
            glyph["box"] = list(map(int, line.split()[1:]))
        elif line == "BITMAP":
            in_bitmap = True
        elif line == "ENDCHAR":
            in_bitmap = False
            code = glyph.get("code", -1)
            if code >= 0:
                w, h, x, y = glyph["box"]
                width_bytes = (w + 7) // 8
                bitmap = [
                    sum(((int(bits, 16) >> (width_bytes * 8 - col - 1)) & 1) << col
                        for col in range(w))
                    for bits in glyph["pixels"]
                ]
                rows[code] = (glyph["advance"], x, y, w, h, bitmap)
        elif in_bitmap:
            glyph["pixels"].append(line)
    return rows


def unifont(path):
    rows = {}
    for line in path.read_text().splitlines():
        code, data = line.split(":")
        # HEX may contain 8x8, 8x16, or 16x16: two/four digits per row.
        height = 8 if len(data) == 16 else 16
        width = 8 if len(data) == height * 2 else 16
        row_size = width // 4
        bitmap = [
            sum(((int(data[i:i + row_size], 16) >> (width - col - 1)) & 1) << col
                for col in range(width))
            for i in range(0, len(data), row_size)
        ]
        rows[int(code, 16)] = (width, 0, 0, width, height, bitmap)
    return rows


def write(name, glyphs):
    data = bytearray()
    for code, (advance, x, y, w, h, bitmap) in sorted(glyphs.items()):
        assert 0 <= code <= 0x10ffff and 0 <= advance < 256 and w <= 16 and h <= 16
        assert -128 <= x < 128 and -128 <= y < 128 and len(bitmap) == h
        data.extend(code.to_bytes(4, "little"))
        data.extend(bytes((advance, x & 255, y & 255, w, h)))
        for row in bitmap + [0] * (16 - h):
            data.extend(row.to_bytes(2, "little"))
    assert len(data) == len(glyphs) * RECORD_SIZE
    (DIR / f"{name}.bin").write_bytes(data)
    print(f"{name}: {len(glyphs)} complete glyphs / {len(data)} bytes")


if __name__ == "__main__":
    write("cozette", bdf(DIR / "source/cozette.bdf"))
    for name in ("unscii-8", "unscii-8-alt", "unscii-16"):
        write(name, unifont(DIR / f"source/{name}.hex"))
