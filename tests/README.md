# Test plan

Run `cargo test --locked` for the implemented compiler subset. Pull requests and pushes to main run this suite on Linux, macOS and Windows. Linux also runs formatting, Clippy and the editor, benchmark and release-tool checks.

Run `python3 -m unittest discover -s benchmarks` to test benchmark output validation. The [benchmark guide](../benchmarks/README.md) includes the full multi-compiler run.

The [document fixtures](fixtures/documents) exercise seventeen supported workflows through the real CLI for both extensions. Integration tests also check nested file diagnostics, previous-PDF preservation, table alignment, math script position, fraction and radical geometry, equation numbering, multi-file citation ordering, matrix and indexed-root placement, package option order, custom bibliography labels and style execution limits, bibliography errors, reuse of transparent images, URL wrapping and annotations, scoped colors, trimmed table rules, named math operators and PNG bounding boxes. Geometry tests cover automatic page breaks, text wrapping, saved layouts and even-page margins. Graphics tests check rotation origins, depth below the baseline, transform order and invalid options. Rotated text and tables are tested with forward references, nested rotations, URI hit areas and constrained page widths. JPEG tests check density, color spaces, reuse of compressed data and recovery from a failed build. The vector fixtures cover SVG geometry, PDF page selection, inherited resources, cropping, intrinsic rotation and reimport of generated graphics. Invalid graphics must preserve the previous build. The [comparison runner](../benchmarks/documents.py) checks sixteen shared sources with the reference engines. The mixed SVG and PDF fixture exercises the native CLI directly.

Layout regression tests measure title and chapter baselines at different class sizes and line spreads, compare contents hierarchy and links, and check sentence spacing and headings near page breaks. Table tests cover a first chunk below existing text, the last baseline of wrapped cells and rule overrides in spanning cells. Other tests measure indentation and blank lines in a numbered code listing, scoped font sizes at paragraph breaks and hanging bibliography entries.

Additional synthetic cases exercise report lists and footnotes, two-column conference titles, table spans and repeated headers, literal listings, author–year citations, project-root lookup and Latin-1 input. Raster tests check the retained image budget and verify pixel values from a constructed binary EPS preview.

Tests cover local class inheritance, scoped and delimited macro parameters, conditional branches, custom environments, piecewise equations, page references and float pages. Original TrueType and CFF fixtures verify contextual glyph selection, ligature widths, embedded subsets and Unicode text mappings. The scale benchmark checks the ordered content, margins and paper size on every requested page.

The style download tests exercise catalogue lookup, archive integrity and size limits, option forwarding, nested dependencies, relative inputs, diagnostics and PDF preservation. A synthetic archive keeps these tests independent of the mirrors. The icon tests inject package responses in memory. They check glyph metrics against the original miniature font, disconnected builds, per-face failures, links, contents entries and recovery on the next build. Once Cargo has fetched the locked dependencies, the tests run without network access.

## PDF layout tests

Run `cargo test --locked --test build layout::` for the PDF layout suite. Pass a narrower name such as `layout::specimens::tables::tabular` to run a single family of tests. The layout specimens exercise both `.tex` and `.rv`. For package icon specimens, run `cargo test --locked --bin rahul-tex package_icon_tests` to exercise the same compiler with controlled download responses. The two builds must produce identical bytes.

- The [geometry assertions](layout/mod.rs) compute expected positions from paper sizes, margins, TeX units, font metrics and line spacing. They also check font scope, wrapping, alignment, heading placement, reading order, page boundaries, footnote reservation and repeated table headers. Long synthetic documents exercise the same rules across page breaks and changes of geometry.
- The [element specimens](layout/specimens) isolate a command, environment or document feature. The [expected records](fixtures/layout) describe physical pages, text runs, baselines, font names and sizes, word spacing, paths, image transforms, link rectangles and destinations. Coordinates use PDF points from the lower-left corner. Text positions are recorded to two decimal places. Identical records across distinct source cases are expected when commands are aliases.
- The inventory test checks the control words in the compiler’s dispatch modules and the named environment branches against compiled specimens. Preamble directives that do not paint marks are exercised through the content they enable.
- For a new element, add a synthetic specimen to the relevant group and an independent measurement when its layout has a defined size or spatial relationship. A failed comparison reports the first changed record and writes the full observed trace under `target/layout-observed/<group>/`. Check the measurements and surrounding content before editing the matching expected section. The workflow runs on pull requests and pushes to main and attaches observed differences on failure.

## CLI acceptance checks

| Scenario | Expected result |
| --- | --- |
| Build each example from a fresh checkout | Both extensions produce identical PDFs beside their sources. |
| Build from a different working directory or with a shared project root | Relative chapters, bibliography files and graphics resolve under the selected project. |
| Introduce an error after a successful build | The command exits nonzero, reports the source location when available and preserves the last PDF. |
| Run `check --json` and `build --json` | Both commands emit the documented result. Only a successful build writes a PDF. |
| Reuse a graphic across repeated page-reference layout passes | One decode per compilation. Both commands list the graphic once in their JSON inputs, and the next build reads any updated bytes. |
| Build or check a 16 MiB entry file, then add one byte | The boundary is accepted and the larger input produces a diagnostic while preserving the last PDF. |
| Pass invalid arguments | The command prints usage on standard error and exits with code 2. |

## VS Code extension

Run `npm test` in `editors/vscode` for dependency-free lint and path tests. Build the CLI in release mode, then run `node test/desktop.cjs "<VS Code desktop executable>" "<absolute path to rahul-tex>"` from that directory. On macOS the desktop executable is `/Applications/Visual Studio Code.app/Contents/MacOS/Code`. The runner creates its own workspace and profile, opens a temporary window, and removes its files on exit. Supply an unpacked extension directory as a third argument to exercise the packaged runtime. Desktop integration covers language recognition, real compiler diagnostics, side-by-side PDF tabs, saving edits, failed builds and preview recovery. It also exercises automatic builds for two open PDFs that share an input, editing, replacing and deleting graphics, sharing a save build with a manual request, closing a preview, canceling a running check and building again. The macOS compiler CI job runs the packaged desktop tests for every pull request. The release rehearsal repeats them on each supported platform.

| Scenario | Expected result |
| --- | --- |
| Run **Rahul TeX: Build and Preview** on a saved `.tex` or `.rv` source | The extension runs the CLI and opens or refreshes the PDF preview. |
| Build from an included chapter or with unsaved edits | The selected main file builds. Unsaved edits are saved first, and canceling the save stops the build. |
| Build after introducing a LaTeX error in an included chapter | Problems shows the CLI diagnostic and the last successful PDF stays visible with a stale indicator. |
| Invoke the command without the CLI installed or in a restricted workspace | The extension explains why a build cannot start and how to resolve it. |

## GitHub and release checks

Run `python3 -m unittest discover -s tools/release` with Python 3.12 to test tag eligibility, changelog selection, dry runs and bundle checksums. The [release guide](../docs/releases.md) explains how to run the four-platform packaging and desktop smoke tests through Actions.

- Before publishing, use a manual release workflow run to package and test the CLI and VSIX on each target. Check the generated checksums and test the unpacked CLI against both example extensions.
- Test a release candidate with the desktop preview runner. Verify that a failed build preserves the last good PDF and reports the source location.
- ZIP import, a local `doctor` command and a downloadable consumer CI example have their acceptance criteria tracked in the [roadmap](../docs/design.md#planned-work).
