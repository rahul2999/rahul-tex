#!/usr/bin/env python3
"""Benchmark complete local source-to-PDF commands on synthetic articles."""
import argparse
import hashlib
import json
import math
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
import unicodedata
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCALE_PAGES = (50, 100, 500, 1000)
CASES = ("note", "brief", "report", "register")
SITES = ("north pier", "outer inlet", "east marsh", "mill pond", "west shore", "reed bed")
NOTES = (
    "Light crossed the water in a narrow band. The team checked the scale against a second gauge.",
    "A brief shower passed before noon. Two observers independently entered the reading in the log.",
    "A steady breeze moved along the open shore. The probe remained below the surface throughout the visit.",
    "The surface was still during the survey. The crew took a second reading after a short interval.",
    "Cloud cover changed during the morning. The observers recorded the water level before leaving.",
    "A clear reflection covered most of the basin. The team inspected the cable and marked the sample bottle.",
    "A small current ran past the marker. The crew checked the reference post from the bank.",
)
TEX_HEADER = r"""\documentclass[11pt,a4paper]{article}
\usepackage[margin=22mm]{geometry}
\usepackage{lmodern}
\setlength{\parindent}{0pt}
\pagestyle{empty}
"""
TYP_HEADER = '''#set page(paper: "a4", margin: 22mm, numbering: none)
#set text(font: "Libertinus Serif", size: 11pt)
#set par(justify: true)
'''
COMMANDS = {
    "rahul-tex": ("build", "article.tex"),
    "pdflatex": ("-interaction=batchmode", "-halt-on-error", "-no-shell-escape", "article.tex"),
    "tectonic": ("--only-cached", "--untrusted", "--reruns", "0", "article.tex"),
    "typst": ("compile", "--ignore-system-fonts", "article.typ"),
}


def register():
    """Three fixed pages with independently spaced tables and repeated headers."""
    tex_pages, typ_pages, text_pages = [], [], []
    for sheet in range(1, 4):
        title = f"Reading register {sheet}"
        rows = [(f"Gauge {n:02}", str(40 + n * 3)) for n in range(12 * (sheet - 1) + 1, 12 * sheet + 1)]
        tex_pages.append("\n".join([
            r"\vspace*{6pt}", rf"\section*{{{title}}}", r"\begin{tabular}{lr}",
            r"\textbf{Instrument} & \textbf{Reading}\\[3pt]",
            *(rf"{name} & {value}\\[2pt]" for name, value in rows),
            r"\end{tabular}",
        ]))
        typ_pages.append("\n".join([
            "#v(6pt)", "= " + title,
            "#table(columns: (auto, auto), align: (left, right), stroke: none,",
            "  inset: (x: 6pt, y: 2pt), [*Instrument*], [*Reading*],",
            *(f"  [{name}], [{value}]," for name, value in rows), ")",
        ]))
        text_pages.append(" ".join([title, "Instrument Reading", *(f"{name} {value}" for name, value in rows)]))
    sources = {
        "tex": TEX_HEADER + r"\begin{document}" + "\n" + "\n\\newpage\n".join(tex_pages) + "\n\\end{document}\n",
        "typ": TYP_HEADER + "\n#pagebreak()\n".join(typ_pages) + "\n",
    }
    return sources, "\f".join(text_pages), []


def survey_volume(pages):
    """A fixed number of survey sheets with distinct prose and measurements on every page."""
    tex_pages, typ_pages, expected = [], [], []
    for sheet in range(1, pages + 1):
        title = f"Survey sheet {sheet}"
        tex, typ, words = [rf"\section*{{{title}}}"], ["= " + title], [title]
        for station in range(6):
            index = (sheet - 1) * 6 + station
            label = f"Station {index + 1}"
            note = f"At the {SITES[index % len(SITES)]}, reading {1701 + index} was recorded. {NOTES[index % len(NOTES)]}"
            tex.append(rf"\textbf{{{label}}}. {note}")
            typ.append(f"*{label}*. {note}")
            words.append(f"{label}. {note}")
        tex_pages.append("\n\n".join(tex))
        typ_pages.append("\n\n".join(typ))
        expected.append(" ".join(words))
    return {
        "tex": TEX_HEADER + "\\begin{document}\n" + "\n\\newpage\n".join(tex_pages) + "\n\\end{document}\n",
        "typ": TYP_HEADER + "\n#pagebreak()\n".join(typ_pages) + "\n",
    }, "\f".join(expected), []


def fixture(case):
    if case.startswith("sheets-"):
        return survey_volume(int(case.removeprefix("sheets-")))
    if case == "register":
        return register()
    if case == "brief":
        title, subtitle = "Harbor service bulletin", "Saturday crossing schedule"
        items = ("Board at the south pier before the morning crossing.",
                 "Carry a lamp when visibility is low.",
                 "Check the tide table before returning to the inlet.")
        label, url = "Read the tide table", "https://example.org/tide-table"
        tex = "\n".join([
            TEX_HEADER.rstrip(), r"\usepackage{hyperref}", r"\begin{document}",
            rf"\section*{{{title}}}", rf"\textit{{{subtitle}}}", r"\begin{itemize}",
            *(r"\item " + item for item in items), r"\end{itemize}",
            rf"\href{{{url}}}{{{label}}}", r"\end{document}", "",
        ])
        typ = "\n\n".join([
            TYP_HEADER.rstrip(), "= " + title, f"#emph[{subtitle}]",
            "\n".join("- " + item for item in items), f'#link("{url}")[{label}]',
        ]) + "\n"
        text = " ".join([title, subtitle, *("• " + item for item in items), label])
        return {"tex": tex, "typ": typ}, text, [url]
    count = {"note": 2, "report": 64}[case]
    blocks = [(True, "Lake survey bulletin"), (False, "Field measurements from the monitoring stations.")]
    for i in range(count):
        site = SITES[i % len(SITES)]
        blocks.append((True, f"Station {i + 1}: {site}"))
        blocks.append((False, f"At the {site}, the staff recorded a depth of {42 + (i * 17) % 119} centimetres. "
                       f"{NOTES[i % len(NOTES)]} The sample number was {901 + i}."))
    tex = "\n\n".join(r"\textbf{" + s + "}" if bold else s for bold, s in blocks)
    typ = "\n\n".join("#strong[" + s + "]" if bold else s for bold, s in blocks)
    sources = {"tex": TEX_HEADER + "\\begin{document}\n" + tex + "\n\\end{document}\n", "typ": TYP_HEADER + typ + "\n"}
    return sources, " ".join(s for _, s in blocks), []


def run_bytes(cmd, *, cwd=None):
    result = subprocess.run(cmd, cwd=cwd, capture_output=True, timeout=120)
    if result.returncode:
        details = (result.stdout + result.stderr).decode("utf-8", errors="replace")
        raise RuntimeError(f"{Path(cmd[0]).name} exited {result.returncode}\n{details[-3000:]}")
    return result.stdout or result.stderr


def run(cmd):
    return run_bytes(cmd).decode("utf-8", errors="strict")


def executable(name):
    path = shutil.which(str(name))
    if not path:
        raise RuntimeError(f"Missing executable: {name}")
    # Preserve the invocation name; pdfTeX selects its format via the pdflatex symlink.
    return os.path.abspath(path)


def normalized(text):
    # Generated prose uses no literal hyphens. Ignore discretionary hyphenation,
    # whitespace, and compatibility ligatures, retaining all other characters.
    return re.sub(r"[\s\u00ad-]+", "", unicodedata.normalize("NFKC", text))


def validate(pdf, expected, links, poppler, check_geometry=False):
    if not pdf.is_file():
        raise RuntimeError("The compiler did not produce a PDF")
    info = run([poppler["pdfinfo"], str(pdf)])
    pages = re.search(r"^Pages:\s+(\d+)$", info, re.M)
    size = re.search(r"^Page size:\s+([\d.]+) x ([\d.]+) pts", info, re.M)
    if not pages or not size or any(abs(float(v) - want) > 1 for v, want in zip(size.groups(), (595.28, 841.89))):
        raise RuntimeError("Expected an A4 PDF with a readable page tree")
    if isinstance(expected, list):
        extracted = run([poppler["pdftotext"], "-layout", "-enc", "UTF-8", str(pdf), "-"])
        actual = [normalized(page) for page in extracted.removesuffix("\f").split("\f")]
        if int(pages[1]) != len(expected) or len(actual) != len(expected):
            raise RuntimeError(f"Expected {len(expected)} pages, got {pages[1]} PDF pages and {len(actual)} text pages")
        for index, (read, want) in enumerate(zip(actual, expected), 1):
            if read != want:
                raise RuntimeError(f"Content or page order differs on page {index}")
    else:
        extracted = run([poppler["pdftotext"], "-enc", "UTF-8", "-nopgbrk", str(pdf), "-"])
        if normalized(extracted) != expected:
            raise RuntimeError("Extracted PDF text differs from the complete fixture in reading order")
    if check_geometry:
        verify_page_geometry(pdf, len(expected), poppler)
    if links:
        rows = run([poppler["pdfinfo"], "-url", str(pdf)]).splitlines()
        actual = {row.split()[-1] for row in rows if re.match(r"^\s*\d+\s", row)}
        if actual != set(links):
            raise RuntimeError("PDF link destinations differ from the fixture")
    return int(pages[1]), pdf.stat().st_size


def verify_page_geometry(pdf, count, poppler):
    # Poppler's bounding boxes use PDF points measured from the top left.
    from xml.etree import ElementTree
    xml = run([poppler["pdftotext"], "-bbox", str(pdf), "-"])
    pages = ElementTree.fromstring(xml).findall(".//{*}page")
    if len(pages) != count:
        raise RuntimeError("Unexpected page count in PDF geometry")
    margin = 22 * 72 / 25.4
    for number, page in enumerate(pages, 1):
        width, height = (float(page.attrib[key]) for key in ("width", "height"))
        if abs(width - 595.28) > 1 or abs(height - 841.89) > 1:
            raise RuntimeError(f"Unexpected paper size on page {number}")
        words = page.findall("{*}word")
        if not words or words[0].text != "Survey":
            raise RuntimeError(f"Missing heading on page {number}")
        if abs(float(words[0].attrib["xMin"]) - margin) > 2:
            raise RuntimeError(f"Heading misplaced on page {number}")
        for word in words:
            x, y, right, bottom = (float(word.attrib[key]) for key in ("xMin", "yMin", "xMax", "yMax"))
            if not (margin - 3 <= x < right <= width - margin + 3 and
                    margin - 4 <= y < bottom <= height - margin + 4):
                raise RuntimeError(f"Text outside the body on page {number}: {word.text!r}")


def build_once(parent, engine, binary, sources, expected, links, poppler, check_geometry=False):
    with tempfile.TemporaryDirectory(dir=parent) as work:
        work = Path(work)
        ext = "typ" if engine == "typst" else "tex"
        (work / f"article.{ext}").write_bytes(sources[ext].encode())
        cmd = [binary, *COMMANDS[engine]]
        start = time.perf_counter_ns()
        run_bytes(cmd, cwd=work)
        elapsed = time.perf_counter_ns() - start
        pages, size = validate(work / "article.pdf", expected, links, poppler, check_geometry)
        return elapsed, pages, size


def cpu_name():
    if sys.platform == "darwin":
        info = subprocess.run(["/usr/sbin/sysctl", "-n", "machdep.cpu.brand_string"],
                              capture_output=True, text=True)
        if info.returncode == 0:
            return info.stdout.strip()
    return platform.processor() or platform.machine()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--suite", choices=("standard", "scale"), default="standard",
                        help="scale measures 50, 100, 500 and 1000-page volumes")
    parser.add_argument("--engines", nargs="+", choices=COMMANDS, default=list(COMMANDS))
    parser.add_argument("--rahul-tex", type=Path, default=ROOT / "target/release/rahul-tex")
    parser.add_argument("--compiler-commit", help="record the full Git SHA used to build the measured Rahul TeX binary")
    parser.add_argument("--runs", type=int, default=20)
    parser.add_argument("--warmups", type=int, default=3)
    parser.add_argument("--json", type=Path, help="save environment, input hashes and raw timed samples")
    parser.add_argument("--write-inputs", type=Path, help="only export the generated sources for inspection or cache setup")
    args = parser.parse_args()
    if args.runs < 1 or args.warmups < 0 or len(set(args.engines)) != len(args.engines):
        parser.error("use positive runs, nonnegative warmups and distinct engines")
    if args.compiler_commit and ("rahul-tex" not in args.engines or not re.fullmatch(r"[0-9a-f]{40}", args.compiler_commit)):
        parser.error("--compiler-commit needs a full lowercase Git SHA and the rahul-tex engine")
    cases = CASES if args.suite == "standard" else [f"sheets-{n}" for n in SCALE_PAGES]
    if args.write_inputs:
        args.write_inputs.mkdir(parents=True, exist_ok=True)
        for name in cases:
            for ext, source in fixture(name)[0].items():
                (args.write_inputs / f"{name}.{ext}").write_bytes(source.encode())
        return

    os.environ.update(LC_ALL="C", TZ="UTC", SOURCE_DATE_EPOCH="1704067200")
    binaries = {e: executable(args.rahul_tex if e == "rahul-tex" else e) for e in args.engines}
    poppler = {tool: executable(tool) for tool in ("pdfinfo", "pdftotext")}
    report = {
        "runner_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        "measured_at_utc": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "os": platform.system(), "os_version": platform.mac_ver()[0] or platform.release(),
        "architecture": platform.machine(), "cpu": cpu_name(), "python": platform.python_version(),
        "suite": args.suite, "runs": args.runs, "warmups": args.warmups,
        "versions": {e: run([b, "--version"]).splitlines()[0] for e, b in binaries.items()},
        "poppler": run([poppler["pdfinfo"], "-v"]).splitlines()[0],
        "cases": {},
    }
    if "rahul-tex" in binaries:
        report["rahul_tex_binary_bytes"] = Path(binaries["rahul-tex"]).stat().st_size
        if args.compiler_commit:
            report["rahul_tex_compiler_commit"] = args.compiler_commit
        report["rahul_tex_binary_sha256"] = hashlib.sha256(Path(binaries["rahul-tex"]).read_bytes()).hexdigest()
    print("fixture  engine      median_ms    p90_ms   pages    pdf_bytes", flush=True)
    with tempfile.TemporaryDirectory(prefix="rahul-tex-bench-") as parent:
        for case in cases:
            sources, text, links = fixture(case)
            expected = [normalized(page) for page in text.split("\f")] if "\f" in text else normalized(text)
            samples = {e: [] for e in binaries}
            for round_no in range(-args.warmups, args.runs):
                offset = round_no % len(args.engines)
                for engine in args.engines[offset:] + args.engines[:offset]:
                    try:
                        ns, pages, size = build_once(parent, engine, binaries[engine], sources, expected, links, poppler, args.suite == "scale")
                    except (OSError, RuntimeError, subprocess.TimeoutExpired) as err:
                        raise RuntimeError(f"{case}/{engine}, round {round_no}: {err}") from err
                    if round_no >= 0:
                        samples[engine].append({"elapsed_ns": ns, "pages": pages, "pdf_bytes": size})
            report["cases"][case] = {
                "source_sha256": {k: hashlib.sha256(v.encode()).hexdigest() for k, v in sources.items()},
                "words": len(re.findall(r"\b\w+\b", text)), "engines": {},
            }
            for engine, data in samples.items():
                times = sorted(s["elapsed_ns"] / 1e6 for s in data)
                pages = sorted({s["pages"] for s in data})
                sizes = [s["pdf_bytes"] for s in data]
                report["cases"][case]["engines"][engine] = {
                    "elapsed_ns": [s["elapsed_ns"] for s in data],
                    "pdf_bytes_min": min(sizes), "pdf_bytes_max": max(sizes), "pages": pages,
                }
                if args.suite == "scale":
                    report["cases"][case]["engines"][engine].update(
                        median_pages_per_second=1000 * len(expected) / statistics.median(times),
                        verified_pages_per_build=len(expected),
                    )
                size = str(min(sizes)) if min(sizes) == max(sizes) else f"{min(sizes)}-{max(sizes)}"
                print(f"{case:8} {engine:10} {statistics.median(times):9.2f} "
                      f"{times[math.ceil(0.9 * len(times)) - 1]:9.2f} "
                      f"{','.join(map(str, pages)):>7} {size:>12}", flush=True)
    if args.json:
        args.json.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
