"""Prepare the bundled glyph programs from the official Latin Modern 2.005 zip.

Maintainer tool only. Run with Python and fontTools when updating font assets.
Normal Cargo builds and the released CLI use the checked-in data directly.
"""
import argparse
import struct
import re
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

from fontTools import subset
from fontTools.pens.boundsPen import BoundsPen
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
    ligatures = list(range(0xFB00, 0xFB05)) if 0xFB00 in cmap else []
    selection.populate(unicodes=CODEPOINTS + ligatures)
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
    custom = {cmap[c]: 391 + i for i, c in enumerate(ligatures)}
    for name in [".notdef", *(cmap[c] for c in CODEPOINTS + ligatures)]:
        charstring = top.CharStrings[name]
        charstring.compile(isCFF2=False)
        data = charstring.bytecode
        output.extend(struct.pack(">HH", custom[name] if name in custom else cffStandardStringMapping[name], len(data)))
        output.extend(data)
    return output


def ligature_metrics(face):
    glyphs = face.getGlyphSet()
    metrics = []
    for code in range(0xFB00, 0xFB05):
        name = face.getBestCmap().get(code)
        if name is None:
            metrics.append((0, 0, 0))
            continue
        glyph = glyphs[name]
        pen = BoundsPen(glyphs)
        glyph.draw(pen)
        metrics.append((round(glyph.width), round(max(0, pen.bounds[3])), round(max(0, -pen.bounds[1]))))
    return metrics


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", help="path to the official lm.zip")
    metrics_file = ASSETS.parents[1] / "src/fonts/metrics.rs"
    source = metrics_file.read_text()
    with ZipFile(parser.parse_args().archive) as archive:
        for stem, name in FACES.items():
            path = f"lm/fonts/opentype/public/lm/{name}.otf"
            raw = archive.read(path)
            if stem in ("lmr10", "lmbx10", "lmri10", "lmbxi10"):
                (ASSETS / f"{name}.otf").write_bytes(raw)
            with TTFont(BytesIO(raw)) as face:
                extra = ligature_metrics(face)
                # The metrics file stores the PDF advances and vertical bounds per face.
                start = source.index(f'name: "{face["name"].getDebugName(6)}"')
                end = source.index("    },", start)
                section = source[start:end]
                for i, key in enumerate(("widths", "above", "below")):
                    def extend(match):
                        numbers = match[1].split(", ")[:118] + [str(row[i]) for row in extra]
                        return f"{key}: [" + ", ".join(numbers) + "]"
                    section = re.sub(rf"{key}: \[([^\]]+)\]", extend, section)
                source = source[:start] + section + source[end:]
                (ASSETS / f"{stem}.glyphs").write_bytes(glyph_data(face))
    metrics_file.write_text(source)
