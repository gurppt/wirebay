#!/usr/bin/env python3
"""Extract screen-space fallback glyphs from X.Org font-misc-misc PCF files."""
import gzip
import struct
import sys
from pathlib import Path

FONTS = (("6x12", 6, 12, 10), ("6x13B", 6, 13, 11), ("5x7", 5, 7, 6))
CODES = list(range(32, 127)) + list(range(160, 256)) + [0x152, 0x153, 0x178, 0x2019, 0x2026, 0x2190, 0x2191, 0x2192, 0x2193]


def convert(path, width, height, ascent):
    source = gzip.decompress(path.read_bytes())
    count = struct.unpack_from("<I", source, 4)[0]
    tables = {}
    for kind, flags, size, offset in struct.iter_unpack("<4I", source[8 : 8 + count * 16]):
        if flags & 0xF != 0xE:
            raise ValueError(f"{path}: expected MSB order and four-byte padding")
        tables[kind] = source[offset + 4 : offset + size]
    metrics, bitmap, encoding = (tables[i] for i in (4, 8, 32))
    glyph_count = struct.unpack_from(">I", bitmap)[0]
    first_x, last_x, first_y, last_y, _ = struct.unpack_from(">5H", encoding)
    offsets = struct.unpack_from(f">{glyph_count}I", bitmap, 4)
    start = 4 + glyph_count * 4 + 16

    def rows(code):
        x, y = code & 0xFF, code >> 8
        if not (first_x <= x <= last_x and first_y <= y <= last_y):
            return rows(ord("?"))
        index = (y - first_y) * (last_x - first_x + 1) + x - first_x
        glyph = struct.unpack_from(">H", encoding, 10 + index * 2)[0]
        if glyph == 0xFFFF:
            return rows(ord("?"))
        left, right, _, rise, fall = (i - 128 for i in metrics[2 + glyph * 5 : 7 + glyph * 5])
        stride = ((right - left + 31) // 32) * 4
        glyph_offset = start + offsets[glyph]
        result = bytearray(height)
        for row in range(rise + fall):
            dst = ascent - rise + row
            if 0 <= dst < height:
                for column in range(right - left):
                    bit = bitmap[glyph_offset + row * stride + column // 8] >> (7 - column % 8) & 1
                    if bit and 0 <= left + column < width:
                        result[dst] |= 1 << (left + column)
        return result

    return b"".join(rows(code) for code in CODES)


if __name__ == "__main__":
    origin = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/usr/share/fonts/X11/misc")
    target = Path(__file__).resolve().parents[1] / "gfx" / "font"
    target.mkdir(exist_ok=True)
    for name, width, height, ascent in FONTS:
        pixels = convert(origin / f"{name}.pcf.gz", width, height, ascent)
        (target / f"{name}.bin").write_bytes(pixels)
