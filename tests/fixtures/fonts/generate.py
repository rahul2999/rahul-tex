"""Regenerate two small original static fonts for OpenType integration tests."""
from pathlib import Path
from fontTools.fontBuilder import FontBuilder
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.t2CharStringPen import T2CharStringPen

GLYPHS = [".notdef", "space", "a", "f", "i", "fi", "beh", "init", "medi", "fina"]
CMAP = {32: "space", 97: "a", 102: "f", 105: "i", 0x628: "beh"}
FEATURES = """
languagesystem DFLT dflt;
languagesystem latn dflt;
languagesystem arab dflt;
feature liga { sub f i by fi; } liga;
feature init { script arab; sub beh by init; } init;
feature medi { script arab; sub beh by medi; } medi;
feature fina { script arab; sub beh by fina; } fina;
"""


def build(truetype):
    builder = FontBuilder(1000, isTTF=truetype)
    builder.setupGlyphOrder(GLYPHS)
    builder.setupCharacterMap(CMAP)
    metrics, outlines = {}, {}
    for number, name in enumerate(GLYPHS):
        width = 300 + 25 * number
        metrics[name] = (width, 0)
        pen = TTGlyphPen(None) if truetype else T2CharStringPen(width, None)
        if name != "space":
            pen.moveTo((0, 0))
            pen.lineTo((width - 25, 0))
            pen.lineTo((width // 2, 500 + 10 * number))
            pen.closePath()
        outlines[name] = pen.glyph() if truetype else pen.getCharString()
    if truetype:
        builder.setupGlyf(outlines)
    else:
        builder.setupCFF("SurveyProbe", {}, outlines, {})
    builder.setupHorizontalMetrics(metrics)
    builder.setupHorizontalHeader(ascent=800, descent=-200)
    builder.setupNameTable({"familyName": "Survey Probe", "styleName": "Regular", "psName": "SurveyProbe"})
    builder.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200, fsType=0)
    builder.setupPost()
    addOpenTypeFeaturesFromString(builder.font, FEATURES)
    builder.font["head"].created = builder.font["head"].modified = 3786912000
    builder.font.recalcTimestamp = False
    builder.save(Path(__file__).with_name("probe.ttf" if truetype else "probe.otf"))


if __name__ == "__main__":
    build(True)
    build(False)
