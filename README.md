# Rahul TeX

Rahul TeX is a standalone Rust CLI that compiles a small subset of LaTeX to selectable-text PDFs. Both `.tex` and `.rv` use the same compiler. The CLI runs offline. The executable includes its fonts, compression and graphics readers.

## Build and run

The project pins Rust 1.100.1 in `rust-toolchain.toml`. With rustup installed, run the following from the repository root. Install the pinned toolchain once before building offline.

```sh
rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy
cargo build --release --locked --offline
./target/release/rahul-tex build examples/hello.tex
./target/release/rahul-tex build examples/hello.rv
```

Cargo uses the committed lockfile and vendored dependencies, so these commands work on a fresh checkout without a network connection.

Each command writes `examples/hello.pdf`. Pass another source path to write a PDF beside that file. Build errors go to standard error and return a nonzero exit code. A failed build preserves the previous PDF. For a nested main file with shared inputs higher in the project, use `rahul-tex build --project-root . edition/main.tex` from the project root.

## VS Code

Install the Rahul TeX VSIX in desktop VS Code 1.149 or later. Put the local CLI on PATH or set `rahulTex.executablePath` to its absolute path. Open a `.tex` or `.rv` file and run **Rahul TeX: Build and Preview** to open the PDF beside your source.

Both formats use LaTeX syntax highlighting. Live checks flag unmatched braces and environments. On save, compiler diagnostics appear in Problems, including errors in chapters and bibliography files. Use **Rahul TeX: Select Main Document** to set the entry point in a multi-file workspace. [Extension setup and settings](editors/vscode/README.md)

To check a document from the terminal, run `rahul-tex check examples/hello.rv`. Both `check` and `build` accept `--json` for editor and script integration. [CLI result format](docs/compatibility.md#checking-documents-and-reading-diagnostics)

## Supported LaTeX

Use the same source syntax in `.tex` and `.rv` files. The [compatibility guide](docs/compatibility.md) includes buildable examples for articles, books, reports, research papers, CVs, letters, slides, tables, and documents with raster or vector graphics.

| Feature | Supported syntax |
| --- | --- |
| Article setup | `article` with `10pt`, `11pt`, or `12pt` and `a4paper` or `letterpaper`. The default is 12 pt on US Letter. Set paper size, orientation and margins with `\geometry{a5paper,landscape,margin=15mm}`. Switch margins for later pages with `\newgeometry` and return to the preamble layout with `\restoregeometry`. |
| Text | Blank-line paragraphs, explicit line breaks, numbered and unnumbered sections, bold, italic, scoped emphasis, monospace, scoped size changes, printable ASCII, common accented Latin letters, and typographic quotes and dashes. |
| Layout | Bulleted and numbered lists, `\setlist[itemize]` spacing and margins, `\setstretch`, `\vspace`, `\vspace*`, named vertical skips, `\\[length]`, `\hrule`, and `\hfill`. Two top-aligned minipages separated by `\hfill` can share a row when their fractions of `\textwidth` fit. |
| Reports and papers | Contents pages, figure and table lists, captions, footnotes, appendices and Roman page numbers. The native `IEEEtran` conference layout supports a full-width title and two text columns. |
| Tables and listings | Wrap text in paragraph or flexible-width columns, span cells, or repeat headers and footers in a `longtable`. Print literal text and Java listings locally with `minted`. |
| Graphics | Size and rotate PNG, JPEG, SVG and PDF graphics with `\includegraphics[width=90pt,angle=90]{signal.jpg}`. Use `\rotatebox[origin=c]{25}{inbound}` for an inline label or wrap a `tabular` to turn the whole table. Select a PDF page with `page=2`. [Vector graphics example](tests/fixtures/documents/vectors.tex) |
| Macros | Preamble `\newcommand` definitions with up to nine required braced arguments, including nested calls. |
| Links | `\href{target}{label}` for HTTP, HTTPS, email, and telephone links. `\url` prints a literal URL and makes it clickable with `hyperref`. `\nolinkurl` prints it without a link. Package options and `\hypersetup` set PDF title, author and link colors. |
| Color | `\definecolor`, `\colorlet`, `\textcolor` and scoped `\color` support named colors, mixes, HTML, RGB, rgb, gray and cmyk. |
| Math | Inline `$...$` or `\(...\)` and display `\[...\]` support letters, digits, parentheses, basic arithmetic, superscripts and subscripts, stacked fractions (`\frac`) and roots (`\sqrt{x}` or `\sqrt[n]{x}`), including inside matrices. Use `align` for numbered rows with `&` alignment points and `\eqref` to reference them. |
| Citations | `\cite` and `\nocite` read from project-local `.bib` files with `\bibliography`. Built-in `plain` and `unsrt` provide numeric references. The native `apalike` subset supports author–year labels and `\citep` with `natbib`. `\bibliographystyle{parts/field-order}` runs a project-local `.bst` program to format and label entries. |

The compiler implements these features directly. It accepts declarations for `amsmath` (equations and matrices), `booktabs` (table rules), `graphicx` (graphics and rotated boxes), `color`, `xcolor`, `geometry`, `enumitem`, `setspace`, `hyperref`, `url`, `inputenc` (UTF-8 or Latin-1), `lmodern`, `fontawesome5`, and `pdfpages`. Reports, books, and documents that load `lmodern` embed a subset of each Latin Modern face containing the glyphs used across the document. It compresses the font and page streams when this reduces their size. Other articles use standard PDF fonts. The compiler chooses line breaks across each paragraph using adjustable word spacing. It tries whole words first and uses bundled US English hyphenation patterns when needed. Vertical layout accounts for glyph heights, descenders, and signed skips. The four supported Font Awesome icons render as vector artwork. Place a compatible `.sty` beside the main document or in a project subdirectory and load it by name, for example `\usepackage{amsmath,parts/survey-math}`. Packages can define commands, declare options and load dependencies. The [package example](tests/fixtures/documents/packages.tex) combines trimmed table rules, a custom math operator, proportional image scaling and a clickable URL. The [matrix example](tests/fixtures/documents/matrix.tex) exercises a local package and bibliography style together. Arbitrary TeX packages, full-page document insertion and general Unicode typesetting are outside the current subset.

Use `\input` and `\include` for multi-file projects. Numbered headings and list items can be labeled and referenced in the same build. Inline `thebibliography` entries also work. The [research paper example](tests/fixtures/documents/research.tex) combines a forward equation reference with citations from its [bibliography](tests/fixtures/documents/parts/sources.bib).

Run `cargo test --locked --offline` to check both input formats and the PDF output.

## Explore the repository

- [Example document](examples/hello.rv) shows what a Rahul TeX source file looks like.
- [Design](docs/design.md) defines what ships first and what follows, including Overleaf ZIP import, GitHub integration, diagnostics, and platform support.
- [Compiler benchmarks](benchmarks/README.md) compares build time and PDF size on reproducible inputs.
- [Test plan](tests/README.md) covers the core workflows.
- [Release guide](docs/releases.md) describes tag-triggered builds.
- [Contributing](CONTRIBUTING.md) describes how to propose and submit changes.
- [Security policy](SECURITY.md) explains how to report vulnerabilities privately.
- [Changelog](CHANGELOG.md) tracks user-visible changes.

Rahul TeX code is licensed under the [MIT License](LICENSE). Run `rahul-tex --licenses` for the bundled font, icon, hyphenation and library notices.
