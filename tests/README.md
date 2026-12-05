# Test plan

Run `cargo test --locked --offline` for the implemented compiler subset. The tables below include planned first-release coverage.

Run `python3 -m unittest discover -s benchmarks` to test benchmark output validation. The [benchmark guide](../benchmarks/README.md) includes the full multi-compiler run.

The [document fixtures](fixtures/documents) exercise seventeen supported workflows through the real CLI for both extensions. Integration tests also check nested file diagnostics, previous-PDF preservation, table alignment, math script position, fraction and radical geometry, equation numbering, multi-file citation ordering, matrix and indexed-root placement, package option order, custom bibliography labels and style execution limits, bibliography errors, reuse of transparent images, URL wrapping and annotations, scoped colors, trimmed table rules, named math operators and PNG bounding boxes. Geometry tests cover automatic page breaks, text wrapping, saved layouts and even-page margins. Graphics tests check rotation origins, depth below the baseline, transform order and invalid options. Rotated text and tables are tested with forward references, nested rotations, URI hit areas and constrained page widths. JPEG tests check density, color spaces, reuse of compressed data and recovery from a failed build. The vector fixtures cover SVG geometry, PDF page selection, inherited resources, cropping, intrinsic rotation and reimport of generated graphics. Invalid graphics must preserve the previous build. The [comparison runner](../benchmarks/documents.py) checks sixteen shared sources with the reference engines. The mixed SVG and PDF fixture exercises the native CLI directly.

Layout regression tests measure title and chapter baselines at different class sizes and line spreads, compare contents hierarchy and links, and check sentence spacing and headings near page breaks. Table tests cover a first chunk below existing text, the last baseline of wrapped cells and rule overrides in spanning cells. Other tests measure indentation and blank lines in a numbered code listing, scoped font sizes at paragraph breaks and hanging bibliography entries.

Additional synthetic cases exercise report lists and footnotes, two-column conference titles, table spans and repeated headers, literal listings, author–year citations, project-root lookup and Latin-1 input. Raster tests check the retained image budget and verify pixel values from a constructed binary EPS preview.

## PDF layout tests

Run `cargo test --locked --offline --test build layout::` for the PDF layout suite. Pass a narrower name such as `layout::specimens::tables::tabular` to run a single family of tests. Every specimen goes through the CLI as both `.tex` and `.rv`. The two builds must produce identical bytes. The test runner needs only the vendored Rust dependencies.

- The [geometry assertions](layout/mod.rs) compute expected positions from paper sizes, margins, TeX units, font metrics and line spacing. They also check font scope, wrapping, alignment, heading placement, reading order, page boundaries, footnote reservation and repeated table headers. Long synthetic documents exercise the same rules across page breaks and changes of geometry.
- The [element specimens](layout/specimens) isolate a command, environment or document feature. The [expected records](fixtures/layout) describe physical pages, text runs, baselines, font names and sizes, word spacing, paths, image transforms, link rectangles and destinations. Coordinates use PDF points from the lower-left corner. Text positions are recorded to two decimal places. Identical records across distinct source cases are expected when commands are aliases.
- The inventory test checks the control words in the compiler’s dispatch modules and the named environment branches against compiled specimens. Preamble directives that do not paint marks are exercised through the content they enable.
- For a new element, add a synthetic specimen to the relevant group and an independent measurement when its layout has a defined size or spatial relationship. A failed comparison reports the first changed record and writes the full observed trace under `target/layout-observed/<group>/`. Check the measurements and surrounding content before editing the matching expected section. The workflow runs on pull requests and pushes to main and attaches observed differences on failure.

## First-release CLI

| Scenario | Expected result |
| --- | --- |
| Build the [example](../examples/hello.rv) and the same source saved as `hello.tex` | Both commands succeed and write a readable PDF beside their respective sources. |
| Build from another directory with spaces and non-ASCII characters in the source and output paths | The CLI resolves relative inputs and images from the source directory and writes the PDF to the requested output directory. |
| Break an included chapter after a successful build | The CLI exits nonzero, reports the included file and line when available, and leaves the previous PDF byte-for-byte unchanged. |
| Build with `--json` | Standard output contains one valid result on success and on failure. Progress and compiler logs go to standard error. |
| Exercise unsupported commands and packages, missing project files and fonts, and unwritable output | Each failure has an actionable diagnostic when the cause is known. Unsupported source constructs identify the affected file and line. |
| Run `doctor` and build the examples on a clean machine with networking disabled | The diagnostic command reports local capabilities. The CLI builds both formats without downloading resources or requiring a separate TeX installation. |

## Overleaf ZIP import

| Scenario | Expected result |
| --- | --- |
| Import a source ZIP with chapters, an image, a bibliography, and a custom TeX file | Extraction preserves file contents and relative paths. Building the main file produces a readable PDF with resolved citations and images. |
| Import a project with multiple possible main documents | The CLI lists candidates and leaves selection to the user. |
| Attempt to import an invalid ZIP, an unsafe path, a symlink, conflicting names, or an archive over the limits | Import reports failure and publishes no partial project or files outside the destination. |
| Import into an existing location | Import reports that the destination exists and preserves its contents. |

## VS Code extension

Run `npm test` in `editors/vscode` for dependency-free lint and path tests. Build the CLI in release mode, then run `node test/desktop.cjs "<VS Code desktop executable>" "<absolute path to rahul-tex>"` from that directory. On macOS the desktop executable is `/Applications/Visual Studio Code.app/Contents/MacOS/Code`. The runner creates its own workspace and profile, opens a temporary window, and removes its files on exit. Supply an unpacked extension directory as a third argument to exercise the packaged runtime. Desktop integration covers language recognition, real compiler diagnostics, side-by-side PDF tabs, saving edits, failed builds and preview recovery.

| Scenario | Expected result |
| --- | --- |
| Run **Rahul TeX: Build and Preview** on a saved `.tex` or `.rv` source | The extension runs the CLI and opens or refreshes the PDF preview. |
| Build from an included chapter or with unsaved edits | The selected main file builds. Unsaved edits are saved first, and canceling the save stops the build. |
| Build after introducing a LaTeX error in an included chapter | Problems shows the CLI diagnostic and the last successful PDF stays visible with a stale indicator. |
| Invoke the command without the CLI installed or in a restricted workspace | The extension explains why a build cannot start and how to resolve it. |

## GitHub and release checks

Run `python3 -m unittest discover -s tools/release` with Python 3.12 to test tag eligibility, changelog selection, dry runs and bundle checksums. The [release guide](../docs/releases.md) explains how to run the four-platform packaging and desktop smoke tests through Actions.

- Before publishing, exercise the example build and artifact steps in release CI with the packaged release candidate and its checksum. After publishing, run the documented workflow in a test repository against the pinned public release on a push and a fork pull request without repository secrets. Verify the PDF artifact and confirm that a broken build fails the check.
- Run CLI tests and clean-install smoke tests for the packaged binaries on macOS arm64 and x64, Linux x64, and Windows x64. Install the VSIX in desktop VS Code on macOS, Linux, and Windows and exercise build, preview, and failure recovery. Record the combinations actually tested.
- Use the same representative ZIP fixture for the terminal, VS Code, and CI acceptance checks. Run routine compiler tests without network access.
