"""Check document semantics across compilers using original, shared TeX sources."""
import argparse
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
        if case in ("report", "graphics", "research", "matrix", "packages"):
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
