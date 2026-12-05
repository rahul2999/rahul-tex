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


def verify_equations(work, pdf):
    xml = ElementTree.fromstring(run(["pdftotext", "-bbox", pdf, "-"], work))
    positions = {}
    for word in xml.iterfind(".//{*}word"):
        x = (float(word.get("xMin")) + float(word.get("xMax"))) / 2
        y = (float(word.get("yMin")) + float(word.get("yMax"))) / 2
        positions.setdefault(word.text, []).append((x, y))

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
        if case in ("report", "graphics", "research"):
            shutil.copytree(FIXTURES / "parts", work / "parts")
        if engine == "rahul-tex":
            run([binary, "build", "main.tex"], work)
        elif engine == "pdflatex":
            args = [engine, "-no-shell-escape", "-interaction=nonstopmode", "-halt-on-error", "main.tex"]
            run(args, work)
            if case == "research":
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
