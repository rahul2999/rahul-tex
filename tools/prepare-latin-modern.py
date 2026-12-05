"""Prepare the bundled glyph programs from the official Latin Modern 2.005 zip.

Maintainer tool only. Run with Python and fontTools when updating font assets.
Normal Cargo builds and the released CLI use the checked-in data directly.
"""
import argparse
import struct
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

from fontTools import subset
from fontTools.cffLib import cffStandardStringMapping
from fontTools.ttLib import TTFont

FACES = {
    "lmr12": "lmroman12-regular",
    "lmr10": "lmroman10-regular",
    "lmbx10": "lmroman10-bold",
    "lmri10": "lmroman10-italic",
    "lmtt10": "lmmono10-regular",
    "lmbxi10": "lmroman10-bolditalic",
    "lmbx12": "lmroman12-bold",
}
CODEPOINTS = [*range(32, 127), 0x2019, 0x2022]
ASSETS = Path(__file__).resolve().parents[1] / "assets" / "latin-modern"


def glyph_data(font):
    cmap = font.getBestCmap().copy()
    options = subset.Options()
    options.desubroutinize = True
    options.notdef_outline = True
    selection = subset.Subsetter(options=options)
    selection.populate(unicodes=CODEPOINTS)
    selection.subset(font)
    top = font["CFF "].cff.topDictIndex[0]
    assert not top.GlobalSubrs and not hasattr(top.Private, "Subrs")

    # Header: font bounds and the CFF private dictionary (hinting and widths).
    buffer = BytesIO()
    top.Private.getCompiler(None, None, isCFF2=False).toFile(buffer)
    private = buffer.getvalue()
    output = bytearray(struct.pack(">4hH", *top.FontBBox, len(private)))
    output.extend(private)
    # One record per supported character, including .notdef as the first entry.
    for name in [".notdef", *(cmap[c] for c in CODEPOINTS)]:
        charstring = top.CharStrings[name]
        charstring.compile(isCFF2=False)
        data = charstring.bytecode
        output.extend(struct.pack(">HH", cffStandardStringMapping[name], len(data)))
        output.extend(data)
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", help="path to the official lm.zip")
    with ZipFile(parser.parse_args().archive) as archive:
        for stem, name in FACES.items():
            path = f"lm/fonts/opentype/public/lm/{name}.otf"
            with TTFont(BytesIO(archive.read(path))) as face:
                (ASSETS / f"{stem}.glyphs").write_bytes(glyph_data(face))
