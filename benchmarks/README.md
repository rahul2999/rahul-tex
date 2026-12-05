# Local PDF compiler benchmarks

These measurements cover the time from starting a compiler process to receiving a finished PDF, and the size of that PDF. The TeX engines receive byte-identical source. Typst receives the same prose, lists, and links in its native markup, giving a separate comparison with another local typesetter.

## Document support build

On December 5, 2026, the document support build passed the ten [shared document checks](../docs/compatibility.md) alongside pdfLaTeX and Tectonic on macOS arm64. The current suite checks sixteen sources and uses BibTeX for the two pdfLaTeX fixtures that read databases. Run it with the release CLI, the reference engines, BibTeX and Poppler on `PATH`. The package fixture uses `pdftohtml -xml` to check text colors and `pdfimages -list` to check scaled image size. The four-page signal plate fixture uses `pdftoppm` to verify the orientation, size and color of the printed panels across layout changes. The pier fixture checks both pages of a vector PDF by extracting their labels and measuring the printed stripes. The harbor signal card checks rotated text and table positions and uses `pdfimages -j` to compare both JPEG placements with the source. pdfLaTeX needs the document classes and packages used by the fixtures, including Beamer and booktabs. Tectonic needs a locally primed bundle containing the same resources. The runner uses cached resources and waits for cross-references to resolve.

```sh
python3 benchmarks/documents.py
```

The table reports median end-to-end build time in milliseconds over 20 measured runs after three warmups on the same machine and synthetic workloads described below. Rahul TeX omitted unused PDF font resources in this build. The note, brief, and report were respectively 1,171, 1,172, and 1,171 bytes smaller than in the earlier measurements. The standalone macOS arm64 executable with PNG support was 878,640 bytes on the measured build. [Raw samples and binary hash](results/document-support-macos-arm64.json)

| Fixture | Rahul TeX | pdfLaTeX | Tectonic | Rahul TeX PDF |
| --- | ---: | ---: | ---: | ---: |
| Note | 7.36 | 48.00 | 111.48 | 8,436 bytes |
| Brief | 7.26 | 108.91 | 154.95 | 10,152 bytes |
| Report | 8.18 | 51.64 | 118.08 | 15,964 bytes |

## Earlier results

Measured on December 5, 2026, on an Apple M5 Max running macOS 27.2.1 (arm64). Rahul TeX 0.1.0-dev was built in release mode from commit `64d29dd` with Rust 1.100.1. The comparison used pdfTeX 1.40.29 in TeX Live 2026, Tectonic 0.17.0, and Typst 0.15.1. The table gives the median and 90th percentile of 20 timed runs for each compiler and fixture. [Raw timings, source hashes, and tool versions](results/macos-arm64.json)

| Fixture | Compiler | Median (ms) | P90 (ms) | Pages | PDF (bytes) |
| --- | --- | ---: | ---: | ---: | ---: |
| Note | Rahul TeX | 7.05 | 7.73 | 1 | 9,607 |
| Note | pdfLaTeX | 46.26 | 47.13 | 1 | 56,024 |
| Note | Tectonic | 105.70 | 106.74 | 1 | 9,527 |
| Note | Typst | 8.40 | 8.74 | 1 | 14,925 |
| Brief | Rahul TeX | 7.57 | 8.16 | 1 | 11,324 |
| Brief | pdfLaTeX | 106.01 | 108.03 | 1 | 69,272 |
| Brief | Tectonic | 145.95 | 153.39 | 1 | 11,012 |
| Brief | Typst | 8.73 | 9.14 | 1 | 17,788 |
| Report | Rahul TeX | 7.89 | 8.50 | 5 | 17,135 |
| Report | pdfLaTeX | 50.14 | 51.33 | 5 | 67,304 |
| Report | Tectonic | 110.55 | 115.06 | 5 | 20,321 |
| Report | Typst | 14.70 | 14.91 | 5 | 49,875 |

Rahul TeX had the lowest median build time on all three fixtures. Tectonic produced the smallest one-page files, by 80 bytes on the note and 312 bytes on the brief. Rahul TeX produced the smallest five-page report, at 17,135 bytes.

## Workloads and measurement

- **Note** contains 83 words, with bold station names and two short sets of field observations.
- **Brief** contains a heading, italic subtitle, three list items, and a clickable link. The validator also checks the link destination.
- **Report** expands the note format to 64 station entries and 2,396 words. Repeated structure and vocabulary affect PDF compression.
- Every input requests A4 paper, 22 mm margins, and 11 pt body type. The TeX documents request Latin Modern. Typst uses its bundled Libertinus Serif and native spacing and heading rules. Glyphs and line breaks can differ across engines.
- Each timed build starts a fresh process in an empty output directory. Source generation, input writes, and output validation take place outside the timed interval. Each engine gets three untimed warmups per fixture. Builds run sequentially, and the starting engine rotates each round to balance order effects. P90 uses the nearest-rank method.
- Compilers use locally available resources and warm OS caches. pdfLaTeX runs once with shell escape disabled. Tectonic uses cached resources, untrusted mode, and zero extra TeX passes. The fixtures have no cross-references or bibliography. Typst uses its embedded fonts with system font discovery disabled.
- After each build, Poppler reads the page count, paper dimensions, and text. The runner compares the full text in reading order, allowing whitespace, discretionary hyphens, and compatibility ligatures. A compiler or validation failure stops the run. PDF sizes above were stable across all timed samples.
- The results describe single-shot CLI builds of these synthetic articles on this machine. First-time setup, editor previews, incremental builds, and larger LaTeX package workloads have different costs.

## Reproduce

Use Python 3.9 or later and put `pdfinfo` and `pdftotext` from Poppler on `PATH`. For the full comparison, also put `pdflatex`, `tectonic`, and `typst` on `PATH`. pdfLaTeX needs the article class, geometry, Latin Modern, and hyperref. To inspect the public inputs and prime an empty Tectonic cache, run the following setup once with network access.

```sh
python3 benchmarks/run.py --write-inputs /tmp/rahul-tex-inputs
tectonic --untrusted --reruns 0 /tmp/rahul-tex-inputs/note.tex
tectonic --untrusted --reruns 0 /tmp/rahul-tex-inputs/brief.tex
```

From the repository root, build the release CLI and run the suite. The benchmark generates its synthetic inputs locally in temporary directories.

```sh
cargo build --release --locked --offline
python3 benchmarks/run.py --runs 20 --warmups 3 --json /tmp/rahul-tex-results.json
```

For a quick Rahul TeX check, select a single engine. To compare a subset of the four supported engines, pass their names after `--engines`. Use `--rahul-tex PATH` to measure a specific Rahul TeX binary.

```sh
python3 benchmarks/run.py --engines rahul-tex --runs 3 --warmups 1
python3 -m unittest discover -s benchmarks
```
