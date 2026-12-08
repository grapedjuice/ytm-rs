"""ytm-rs: makes the tiny fonts the font fallback tests in `family.rs` use.

    python make.py   (needs fontTools)

- `text.ttf`: plain outlines for 1, ♥ and 😀, like a text font with symbols.
- `color.ttf`: the same outlines, plus `COLR` color glyphs for 1, ♥ and 😀, like Segoe UI Emoji.
- `mapped.ttf`: maps ♥ and 😀 but has no outlines or bitmaps for them,
  like a bitmap-only emoji font that lacks a bitmap.
"""

from pathlib import Path

from fontTools.colorLib.builder import buildCOLR, buildCPAL
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

HERE = Path(__file__).parent
CMAP = {0x31: "one", 0x2665: "heart", 0x1F600: "grin"}


def square():
    pen = TTGlyphPen(None)
    pen.moveTo((100, 0))
    pen.lineTo((100, 700))
    pen.lineTo((500, 700))
    pen.lineTo((500, 0))
    pen.closePath()
    return pen.glyph()


def build(name, *, outlines=True, color=False, cmap=CMAP):
    order = [".notdef", *CMAP.values()]
    if color:
        order += [f"{g}.layer" for g in CMAP.values()]
    fb = FontBuilder(1000, isTTF=outlines)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap(cmap)
    if outlines:
        fb.setupGlyf({g: square() for g in order})
    fb.setupHorizontalMetrics({g: (600, 100) for g in order})
    fb.setupHorizontalHeader(ascent=800, descent=-200)
    fb.setupNameTable({"familyName": name, "styleName": "Regular"})
    fb.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
    fb.setupPost()
    if not outlines:
        fb.setupMaxp()
    if color:
        fb.font["COLR"] = buildCOLR({g: [(f"{g}.layer", 0)] for g in CMAP.values()})
        fb.font["CPAL"] = buildCPAL([[(1.0, 0.0, 0.0, 1.0)]])
    fb.save(HERE / f"{name.lower()}.ttf")


build("Text")
build("Color", color=True)
build("Mapped", outlines=False, cmap={0x2665: "heart", 0x1F600: "grin"})
