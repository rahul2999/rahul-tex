"""Check document semantics across compilers using original, shared TeX sources."""
import argparse
import math
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unicodedata
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "tests" / "fixtures" / "documents"

# Expected body text in page and reading order. Fonts, margins, running furniture,
# and decorative bullets can vary between classes and engines.
PAGES = {
    "article": [["Coastal survey", "Field team", "1 Stations", "The next visit is in section 1.1.",
                 "1.1 Route", "1. North pier", "(a) West lamp", "2. South pier",
                 "Revisit item 1a in section 1."]],
    "research": [["Harbor measurements", "equation (2)", "method of [2, 1].",
                  "The inline correction", "decreases with sample size.", "Equation (1)",
                  "References", "[1]", "Dana Avery.", "Station calibration.", "Coastal Methods",
                  "[2]", "Mira Zhou.", "Reading the tide.", "Harbor Press, 2022."]],
    "matrix": [["Coastal methods", "The response matrix", "Station", "Depth", "North", "12", "South", "16", "calibration follows [R2020, R2022].",
                "References", "[R2022]", "Reading the tide", "(2022). Harbor Press.",
                "[R2020]", "Station calibration.", "Coastal Methods (2020)."]],
    "signals": [["Harbor signal card", "landward edge.", "Orientation", "mounted sideways.",
                 "The table lists", "Field copy", "pocket card."]],
    "plates": [["Station plan", "starting point."], ["Quarter turn", "ninety degrees."],
               ["Oblique view", "back in effect."], ["Side entrance", "upper right."]],
    "packages": [["North pier survey", "Two gauges recorded", "Station", "High", "Low", "Samples",
                  "North", "8", "2", "12", "South", "7", "3", "10", "full rank.",
                  "rank(M) = dim(V)", "for both stations", "Signal key", "Archive:",
                  "https://example.org/field_log?site=A%20B#north", "Local identifier: north_pier_sample_12."]],
    "report": [["Chapter 1", "Water levels", "See section 1.1."],
               ["1.1 Results", "The reading at West pier was stable."]],
    "book": [["Chapter 1", "First crossing", "The ferry sailed."], [],
             ["Chapter 2", "Return trip", "The route began in chapter 1."]],
    "letter": [["Harbor office", "South pier", "5 December 2026", "Station keeper", "North pier",
                "Dear colleague,", "The survey is ready.", "Regards,", "Field team"]],
    "slides": [["Harbor survey", "Field team"], ["Findings", "Clear weather", "Stable water"]],
    "paper": [["1 Measurements", "The model uses", "xi+y2", "Earlier surveys agree [1, 2].",
               "References", "[1]", "Field team.", "Tide readings.", "[2]", "Coast group.", "Wind readings."]],
    "cv": [["Field technician", "Experience", "Harbor office", "Surveyed moorings",
            "Maintained records", "Field notes"]],
    "template": [["Visit log", "Field station Harbor.", "Field station North."]],
    "piers": [["Pier identification", "North pier", "South pier"]],
    "graphics": [["Signal chart", "The same image at a smaller size.", "End of chart."]],
    "data": [["1 Observations", "Pier", "Tide", "Depth", "North", "High", "17", "South", "Low",
              "4", "End of section 1."]],
}


def run(args, cwd):
    result = subprocess.run(args, cwd=cwd, capture_output=True, timeout=60)
    if result.returncode:
        trace = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError(f"{args[0]} failed\n{trace[-1500:]}")
    return result.stdout.decode("utf-8", errors="replace")


def normalize(text):
    return "".join(unicodedata.normalize("NFKC", text).split())


def word_positions(work, pdf):
    xml = ElementTree.fromstring(run(["pdftotext", "-bbox", pdf, "-"], work))
    positions = {}
    for word in xml.iterfind(".//{*}word"):
        x = (float(word.get("xMin")) + float(word.get("xMax"))) / 2
        y = (float(word.get("yMin")) + float(word.get("yMax"))) / 2
        positions.setdefault(word.text, []).append((x, y))
    return positions


def verify_equations(work, pdf):
    positions = word_positions(work, pdf)
    signs = sorted(positions.get("=", []), key=lambda point: point[1])
    if len(signs) != 2 or abs(signs[0][0] - signs[1][0]) > 0.5:
        raise ValueError("expected two rows aligned at the equals sign")
    for row, ((x, y), numerator, denominator) in enumerate(zip(signs, "AC", "BD"), 1):
        tags = positions.get(f"({row})", [])
        if not any(tx > x and abs(ty - y) < 2 for tx, ty in tags):
            raise ValueError(f"missing number beside equation {row}")
        tops, bottoms = positions.get(numerator, []), positions.get(denominator, [])
        if len(tops) != 1 or len(bottoms) != 1:
            raise ValueError(f"missing fraction in equation {row}")
        (top_x, top_y), (bottom_x, bottom_y) = tops[0], bottoms[0]
        if abs(top_x - bottom_x) > 1 or not (top_y < y < bottom_y):
            raise ValueError(f"fraction in equation {row} is not vertically stacked")
    if "√" not in positions:
        raise ValueError("missing square root")


def verify_matrix(work, pdf):
    positions = word_positions(work, pdf)

    def one(word):
        points = positions.get(word, [])
        if len(points) != 1:
            raise ValueError(f"expected exactly one matrix token {word!r}")
        return points[0]

    (ax, ay), (bx, by), (cx, cy), (dx, dy) = map(one, "abcd")
    if max(abs(ax-cx), abs(bx-dx), abs(ay-by), abs(cy-dy)) > 1 or bx <= ax or cy <= ay:
        raise ValueError("matrix cells do not form two aligned rows and columns")
    for degree, operand in [("3", "x"), ("n" if "n" in positions else "n+1", "w")]:
        ix, iy = one(degree)
        x, y = one(operand)
        if ix >= x or iy >= y:
            raise ValueError(f"root degree {degree} must be above and left of {operand}")


def verify_package_output(work, pdf):
    info = run(["pdfinfo", pdf], work)
    size = re.search(r"^Page size:\s+([\d.]+) x ([\d.]+) pts", info, re.M)
    if not size or any(abs(float(v) - expected) > 0.1
                       for v, expected in zip(size.groups(), (595.276, 419.528))):
        raise ValueError("expected landscape A5 paper")
    if not re.search(r"^Title:\s+North pier survey$", info, re.M):
        raise ValueError("missing document title")
    uri = "https://example.org/field_log?site=A%20B#north"
    urls = run(["pdfinfo", "-url", pdf], work).splitlines()[1:]
    if len(urls) != 1 or urls[0].split()[-1] != uri:
        raise ValueError("expected exactly one annotation with the full archive URL")
    images = run(["pdfimages", "-list", pdf], work).splitlines()
    if not any(row[2:5] == ["image", "12", "8"] and row[12:14] == ["32", "32"]
               for row in map(str.split, images)):
        raise ValueError("expected a proportionally scaled 12 by 8 PNG at 32 ppi")

    page = ElementTree.fromstring(run(["pdftohtml", "-xml", "-i", "-stdout", pdf], work)).find("page")
    palette = {el.get("id"): bytes.fromhex(el.get("color")[1:]) for el in page.findall("fontspec")}
    expected = {"North pier survey": (20, 86, 120), "Signal key": (15, 65, 90)}
    for label, rgb in expected.items():
        matches = [node for node in page.findall("text") if "".join(node.itertext()).strip() == label]
        if len(matches) != 1 or max(abs(a-b) for a, b in zip(palette[matches[0].get("font")], rgb)) > 2:
            raise ValueError(f"incorrect text color for {label!r}")


def verify_signals(work, pdf):
    words = ElementTree.fromstring(run(["pdftotext", "-bbox", pdf, "-"], work))
    boxes = [(w.text, tuple(float(w.get(k)) for k in ("xMin", "yMin", "xMax", "yMax")))
             for w in words.iterfind(".//{*}word")]
    def box(label):
        return next(bounds for word, bounds in boxes if word == label)

    berth, buoys, depth = (box(w) for w in ("Berth", "Buoys", "Depth"))
    alder, birch = box("Alder"), box("Birch")
    if (max(abs(berth[0] - b[0]) for b in (buoys, depth)) > 0.3
            or not (depth[3] < buoys[1] and buoys[3] < berth[1])
            or not (berth[2] < alder[0] and alder[2] < birch[0])
            or abs(alder[3] - berth[3]) > 0.3):
        raise ValueError("rotated tabular lost its reading direction or cell alignment")

    urls = run(["pdfinfo", "-url", pdf], work).splitlines()[1:]
    if len(urls) != 1 or urls[0].split()[-1] != "https://example.org/harbor/inbound":
        raise ValueError("missing link on rotated label")

    # Poppler may split an angled word into several runs. Reassemble the glyphs
    # between the two upright words and check that they rise from left to right.
    after = box("label")
    before = max((b for word, b in boxes if word == "the" and b[2] < after[0]),
                 key=lambda b: -abs(b[1] - after[1]))
    tilted = sorted(((b[0], b[1], word) for word, b in boxes
                     if b[0] >= before[2] and b[2] <= after[0]
                     and abs(b[1] - before[1]) < 14))
    if "".join(w for _, _, w in tilted) != "inbound" or tilted[0][1] - tilted[-1][1] < 8:
        raise ValueError("angled inline label is missing or misplaced")

    images = [line.split() for line in run(["pdfimages", "-list", pdf], work).splitlines()[2:]]
    if (len(images) != 2 or any(row[3:5] != ["144", "48"] or row[8] != "jpeg" for row in images)
            or images[0][10:12] != images[1][10:12]
            or [row[12:14] for row in images] != [["76", "76"], ["152", "152"]]):
        raise ValueError("expected one JPEG object placed at two scales")
    run(["pdfimages", "-j", pdf, "extracted"], work)
    original = (FIXTURES / "parts" / "channel-key.jpg").read_bytes()
    if any((work / f"extracted-{i:03}.jpg").read_bytes() != original for i in range(2)):
        raise ValueError("embedded JPEG differs from the source")


def verify_piers(work, pdf):
    if run(["pdfimages", "-list", pdf], work).splitlines()[2:]:
        raise ValueError("expected both PDF cards to retain their vector artwork")
    ppm = subprocess.check_output(["pdftoppm", "-r", "72", "-singlefile", pdf], cwd=work)
    _, dims, _, pixels = ppm.split(b"\n", 3)
    width, _ = map(int, dims.split())
    # The north card has a horizontal stripe across its bottom, the rotated
    # south card a vertical stripe down its left. Measure each at 72 dpi.
    for color, expected in [((43, 140, 128), (180, 18)), ((242, 176, 82), (6, 64))]:
        points = [i // 3 for i in range(0, len(pixels), 3)
                  if abs(pixels[i] - color[0]) <= 2 and abs(pixels[i+1] - color[1]) <= 2
                  and abs(pixels[i+2] - color[2]) <= 2]
        if not points:
            raise ValueError("missing PDF card stripe")
        xs = [point % width for point in points]
        actual = max(xs)-min(xs)+1, points[-1]//width - points[0]//width + 1
        scale = (64 * 72 / 25.4) / 180
        if any(abs(value - want * scale) > 2 for value, want in zip(actual, expected)):
            raise ValueError(f"incorrect PDF crop, rotation or scale: stripe measures {actual}")


def verify_plates(work, pdf):
    xml = ElementTree.fromstring(run(["pdftotext", "-bbox", pdf, "-"], work))
    mm = 72 / 25.4
    pt = 72 / 72.27
    headings = []
    footers = []
    for page, (title, left, right, width, height, angle) in enumerate([
        ("Station", 18, 18, 90, 60, 0), ("Quarter", 36, 12, 90, 60, 90),
        ("Oblique", 18, 18, 90, 60, -30), ("Side", 36, 12, 67.5, 45, -90),
    ], 1):
        node = xml.findall(".//{*}page")[page - 1]
        if abs(float(node.get("width")) - 148 * mm) > 0.1 or abs(float(node.get("height")) - 210 * mm) > 0.1:
            raise ValueError(f"page {page}: changed physical paper size")
        word = next(w for w in node.iterfind(".//{*}word") if w.text == title)
        if abs(float(word.get("xMin")) - left * mm) > 0.15:
            raise ValueError(f"page {page}: incorrect left margin")
        headings.append(float(word.get("yMin")))
        footer = next(w for w in node.iterfind(".//{*}word") if w.text == str(page))
        footer_x = (float(footer.get("xMin")) + float(footer.get("xMax"))) / 2
        if abs(footer_x - (148 + left - right) * mm / 2) > 0.15:
            raise ValueError(f"page {page}: footer is outside the text area center")
        footers.append(float(footer.get("yMin")))

        # Measure the colored ink and sample three panels of the asymmetric PNG.
        # This checks orientation, scale and transparency after PDF rendering.
        ppm = subprocess.check_output(["pdftoppm", "-r", "72", "-f", str(page),
                                       "-l", str(page), "-singlefile", pdf], cwd=work)
        magic, dims, maximum, pixels = ppm.split(b"\n", 3)
        columns, rows = map(int, dims.split())
        if magic != b"P6" or maximum != b"255" or len(pixels) != 3 * rows * columns:
            raise ValueError("unexpected Poppler raster format")
        colored = [i for i, (r, g, b) in enumerate(zip(pixels[::3], pixels[1::3], pixels[2::3]))
                   if max(r, g, b) - min(r, g, b) > 20]
        if not colored:
            raise ValueError(f"page {page}: missing image")
        xs = [i % columns for i in colored]
        x0, x1, y0, y1 = min(xs), max(xs), colored[0] // columns, colored[-1] // columns
        for token in node.iterfind(".//{*}word"):
            if float(token.get("xMax")) >= x0 and float(token.get("xMin")) <= x1:
                if float(token.get("yMax")) > y0 - 2 and float(token.get("yMin")) < y1 + 2:
                    raise ValueError(f"page {page}: insufficient space between the graphic and text")
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        sin, cos = math.sin(math.radians(angle)), math.cos(math.radians(angle))
        w, h = width * pt, height * pt
        if (abs(cx - (148 + left - right) * mm / 2) > 1.5
                or abs(x1 - x0 + 1 - (w * abs(cos) + h * abs(sin))) > 2
                or abs(y1 - y0 + 1 - (w * abs(sin) + h * abs(cos))) > 2):
            raise ValueError(f"page {page}: incorrect rotated image bounds")
        for dx, dy, expected in [(-w/3, h/4, (18, 81, 127)), (w/3, h/4, (244, 221, 188)),
                                 (-w/3, -h/4, (95, 188, 182))]:
            x = round(cx + dx * cos - dy * sin)
            y = round(cy - dx * sin - dy * cos)
            offset = 3 * (y * columns + x)
            if max(abs(a-b) for a, b in zip(pixels[offset:offset+3], expected)) > 8:
                raise ValueError(f"page {page}: incorrect signal panel orientation or opacity")
    for y, expected in zip(footers, (0, -4 * mm, 0, -4 * mm)):
        if abs(y - footers[0] - expected) > 0.1:
            raise ValueError("incorrect footer after a geometry change")
    for y, expected in zip(headings, (0, 7 * mm, 0, 7 * mm)):
        if abs(y - headings[0] - expected) > 0.1:
            raise ValueError("incorrect top margin after changing, restoring or loading geometry")


def verify(work, case):
    pdf = "main.pdf"
    raw = run(["pdftotext", "-layout", pdf, "-"], work)
    pages = raw.removesuffix("\f").split("\f")
    if len(pages) != len(PAGES[case]):
        raise ValueError(f"expected {len(PAGES[case])} pages, got {len(pages)}")
    for number, (page, expected) in enumerate(zip(pages, PAGES[case]), 1):
        body = normalize(page)
        for phrase in expected:
            _, separator, body = body.partition(normalize(phrase))
            if not separator:
                raise ValueError(f"missing or misplaced on page {number}: {phrase!r}")
    if case == "research":
        verify_equations(work, pdf)
        if normalize("Unused record") in normalize(raw):
            raise ValueError("uncited bibliography entry was printed")
    if case == "matrix":
        verify_matrix(work, pdf)
    if case == "signals":
        verify_signals(work, pdf)
    if case == "piers":
        verify_piers(work, pdf)
    if case == "plates":
        verify_plates(work, pdf)
    if case == "packages":
        verify_package_output(work, pdf)
    if case == "slides":
        info = run(["pdfinfo", pdf], work)
        size = re.search(r"^Page size:\s+([\d.]+) x ([\d.]+) pts", info, re.M)
        if not size or any(abs(float(v) - expected) > 0.1
                           for v, expected in zip(size.groups(), (453.543, 255.118))):
            raise ValueError("expected 160 by 90 mm slides")
    if case == "graphics":
        listing = run(["pdfimages", "-list", pdf], work)
        kinds = [match[1] for match in re.finditer(r"^\s*1\s+\d+\s+(image|smask)\s+12\s+8\b", listing, re.M)]
        if kinds.count("image") < 1 or kinds.count("smask") < 1:
            raise ValueError("missing 12 by 8 pixel image or transparency mask")
    if case == "cv" and "https://example.org/field" not in run(["pdfinfo", "-url", pdf], work).split():
        raise ValueError("missing CV link destination")


def check(engine, case, binary):
    with tempfile.TemporaryDirectory(prefix="rahul-tex-doc-") as tmp:
        work = Path(tmp)
        shutil.copyfile(FIXTURES / f"{case}.tex", work / "main.tex")
        if case == "template":
            shutil.copyfile(FIXTURES / "field-notes.sty", work / "field-notes.sty")
        if case in ("report", "graphics", "research", "matrix", "packages", "plates", "signals", "piers"):
            shutil.copytree(FIXTURES / "parts", work / "parts")
        if engine == "rahul-tex":
            run([binary, "build", "main.tex"], work)
        elif engine == "pdflatex":
            args = [engine, "-no-shell-escape", "-interaction=nonstopmode", "-halt-on-error", "main.tex"]
            run(args, work)
            if case in ("research", "matrix"):
                run(["bibtex", "main"], work)
                run(args, work)
            run(args, work)  # Resolve forward references and citations.
        else:
            run([engine, "--only-cached", "--untrusted", "main.tex"], work)
        verify(work, case)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    engines = ("rahul-tex", "pdflatex", "tectonic")
    parser.add_argument("--engines", nargs="+", choices=engines, default=engines)
    parser.add_argument("--rahul-tex", type=Path, default=ROOT / "target/release/rahul-tex")
    args = parser.parse_args()
    failures = 0
    for engine in args.engines:
        for case in PAGES:
            try:
                check(engine, case, args.rahul_tex.resolve())
            except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired) as exc:
                failures += 1
                print(f"{engine:10} {case:8} FAIL: {exc}", flush=True)
            else:
                print(f"{engine:10} {case:8} OK", flush=True)
    return int(bool(failures))


if __name__ == "__main__":
    raise SystemExit(main())
