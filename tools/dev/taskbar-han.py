"""Build the taskbar fallback from Z Labs Pixel 12px M CN (Build_20260519).

Run with Python and kbitfont==0.0.12, passing data/ZLabsPixel_12px_M_CN.kbitx
from https://github.com/Astro-2539/ZLabs-Pixel-12px as the sole argument.
The source's 12px cell has 10 rows above its baseline.
"""

import sys
from pathlib import Path

from kbitfont import KbitFont


def included(code):
    return (0x3000 <= code <= 0x303E or 0x3400 <= code <= 0x9FFF
            or 0xFF01 <= code <= 0xFF60 or 0x20000 <= code <= 0x323AF)


def main(source):
    font = KbitFont.load_kbitx(source)
    assert (font.props.em_ascent, font.props.em_descent) == (10, 2)
    records = bytearray()
    for code, glyph in sorted(font.characters.items()):
        if not included(code):
            continue
        top = font.props.em_ascent - glyph.y
        assert glyph.advance == 12 and 0 <= glyph.x <= 12 - glyph.width
        assert 0 <= top <= 12 - glyph.height
        bits = bytearray(18)
        for y, row in enumerate(glyph.bitmap, top):
            for x, value in enumerate(row, glyph.x):
                if value >= 128:
                    bit = y * 12 + x
                    bits[bit // 8] |= 0x80 >> (bit % 8)
        records.extend(code.to_bytes(4, "little") + bits)
    target = Path(__file__).resolve().parents[2] / "art/assets/fonts/taskbar-han.bin"
    target.write_bytes(records)


if __name__ == "__main__":
    main(sys.argv[1])
