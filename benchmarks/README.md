# Compiler benchmarks

These benchmarks measure the elapsed time to start a local compiler process and write a finished PDF. Every timed output is checked. The comparison uses generated documents that can be inspected and reproduced from this repository.

## Results

Measured on 2026-12-05 using Apple M5 Max, macOS 27.2.1 (arm64). Rahul TeX was built from [commit 8646bff](https://github.com/rahul2999/rahul-tex/commit/8646bff2b10b9cee684a15b07b1713772a76f74f) in release mode with Rust 1.100.1. The executable measured 2,084,576 bytes. The comparison used pdfTeX 1.40.29, Tectonic 0.17.0 and Typst 0.15.1. [Raw samples, input and binary hashes, and tool versions](results/layout-macos-arm64.json)

**Build time in milliseconds.** Each cell gives the median and P90 of 20 timed processes after three warmups per fixture and engine. Lower values indicate shorter builds.

| Fixture | Rahul TeX | pdfLaTeX | Tectonic | Typst |
| --- | ---: | ---: | ---: | ---: |
| Note | 7.37 / 8.11 | 47.99 / 49.45 | 110.56 / 114.46 | 8.66 / 9.10 |
| Brief | 7.40 / 7.78 | 109.28 / 111.01 | 154.75 / 159.77 | 8.72 / 9.16 |
| Report | 8.92 / 9.16 | 52.03 / 52.34 | 116.99 / 118.61 | 15.06 / 15.45 |
| Register | 7.36 / 7.72 | 53.35 / 53.71 | 115.07 / 116.52 | 10.29 / 10.58 |

**PDF size in bytes.** All four engines produced one page for the note and brief, five pages for the report and three pages for the register. Sizes were stable across all timed runs.

| Fixture | Rahul TeX | pdfLaTeX | Tectonic | Typst |
| --- | ---: | ---: | ---: | ---: |
| Note | 8,621 | 56,024 | 9,527 | 14,925 |
| Brief | 10,152 | 69,272 | 11,012 | 17,788 |
| Report | 20,986 | 67,304 | 20,321 | 49,875 |
| Register | 9,718 | 75,193 | 10,380 | 27,670 |

## Large documents

On 2026-12-06, an Apple M5 Max running macOS 27.2.1 (arm64) built each survey volume in seven timed processes after one warmup per engine. Each of the three TeX compilers received identical LaTeX. Typst received the equivalent native source. Times are milliseconds. Throughput includes process startup and PDF writing. [Raw samples, input hashes, binary hash and measured compiler commit](results/scale-macos-arm64.json)

| Pages | Rahul TeX median / P90 (ms) | Rahul TeX pages/s | Rahul TeX PDF bytes | pdfLaTeX median (ms) | Tectonic median (ms) | Typst median (ms) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 50 | 12.56 / 13.36 | 3,982 | 80,284 | 105.21 | 129.61 | 16.38 |
| 100 | 17.56 / 18.36 | 5,694 | 149,055 | 126.28 | 150.09 | 23.82 |
| 500 | 56.72 / 64.09 | 8,815 | 699,273 | 294.99 | 329.00 | 80.40 |
| 1,000 | 105.19 / 105.74 | 9,506 | 1,389,020 | 508.00 | 535.88 | 152.71 |

Each sheet has a unique heading, six numbered stations and six readings in wrapped prose. Explicit page breaks fix the expected membership of each sheet. After every build, including warmups, Poppler checked every page's A4 dimensions, complete normalized text in reading order, the heading's left margin and the bounding box of every word. All 52,800 page checks passed. Geometry checks allow 2 PDF points for heading alignment and 3 horizontal or 4 vertical points at body boundaries. The text check tolerates whitespace, line-end hyphenation and compatibility ligatures.

At 1,000 pages the generated PDFs measured 1,389,020 bytes for Rahul TeX, 1,094,495 for pdfLaTeX, 1,268,402 for Tectonic and 3,661,344 for Typst. Rahul TeX used a 3,627,008-byte release executable built with Rust 1.100.1. The runs used pdfTeX 1.40.29, Tectonic 0.17.0, Typst 0.15.1 and Poppler 26.11.0 with warm resource caches.

These volumes measure text-heavy sheets with controlled pagination. Page membership, text and margin checks can all pass with different glyph shapes and line breaks. The [layout tests](../tests/README.md#pdf-layout-tests) separately check baselines, mathematical layout, automatic page breaks, embedded fonts and float placement. Complex mathematics, images and package execution have different performance profiles.

Repeat the scale run from a clean checkout with the release binary and reference tools on PATH.

~~~sh
cargo build --release --locked --offline
python3 benchmarks/run.py --suite scale --runs 7 --warmups 1 --compiler-commit "$(git rev-parse HEAD)" --json scale-results.json
~~~

## Workloads and validation

| Fixture | Input | Checks after every build |
| --- | --- | --- |
| Note | 83 words of survey observations, including bold station labels | Page count, A4 dimensions and complete text in reading order |
| Brief | A heading, an italic subtitle, a list and a hyperlink | Complete text, page information and link destination |
| Report | 64 station entries and 2,396 words | Page information and complete text through the final entry |
| Register | Three pages containing 36 table rows, numeric columns, repeated headings and explicit vertical spacing | Three pages in order and every label and value on its expected page |

The three TeX compilers receive identical source bytes. Typst receives equivalent content in its native markup. The inputs request A4 paper, 22 mm margins and 11 pt text. Typst uses its bundled Libertinus Serif. The TeX sources request Latin Modern. Different typography and layout rules can change PDF size and line breaks. These measurements cover warm-cache command-line builds of these four fixtures.

Each build starts in a fresh temporary directory. The runner times only the compiler subprocess. It rotates engine order between rounds and calculates P90 with the nearest-rank method. Sources are written and PDFs are validated outside the timed interval. pdfLaTeX runs once with shell escape disabled. Tectonic uses cached resources in untrusted mode with zero extra reruns. The timed documents do not require reference passes. Typst disables system font discovery.

## Reproduce

Use Python 3.9 or newer and Poppler's `pdfinfo` and `pdftotext`. For all four columns, put `pdflatex`, `tectonic` and `typst` on PATH. Install the article class, geometry, Latin Modern and hyperref for pdfLaTeX. If Tectonic has an empty resource cache, export the inputs and run each once with network access before measuring.

```sh
python3 benchmarks/run.py --write-inputs /tmp/rahul-tex-inputs
for fixture in note brief report register; do
  tectonic --untrusted --reruns 0 "/tmp/rahul-tex-inputs/$fixture.tex"
done
```

Build the pinned CLI from a clean checkout and run all engines. The commit argument identifies the code used to build the binary. The report also hashes the actual executable and benchmark runner.

```sh
cargo build --release --locked --offline
python3 benchmarks/run.py --runs 20 --warmups 3 --compiler-commit "$(git rev-parse HEAD)" --json results.json
```

For a quick local check, run `python3 benchmarks/run.py --engines rahul-tex --runs 3 --warmups 1`. Use `--rahul-tex PATH` for a separately built executable. When comparing revisions, keep the same runner, engine versions, inputs, machine and cache settings.

## Document compatibility checks

The separate [document suite](documents.py) passed all 48 combinations of 16 shared fixtures and three TeX compilers during this measurement update. It checks page order, reference resolution, selected geometry, graphics, citations and links. It covers different documents from the timed workloads. The [compatibility guide](../docs/compatibility.md) describes the assertions and known gaps.

Run `python3 benchmarks/documents.py` with BibTeX, the required classes and packages, a primed Tectonic cache and Poppler's PDF tools on PATH. Use `--engines rahul-tex` for a native-only run. The standalone Rust [layout suite](../tests/README.md#pdf-layout-tests) also checks physical positions directly.

Earlier results remain available for the original three workloads. [Initial measurements](results/macos-arm64.json) · [Document-support measurements](results/document-support-macos-arm64.json)
