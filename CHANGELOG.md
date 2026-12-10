# Changelog

## Unreleased

- Build or check UTF-8 Markdown reports with the CLI and preview them in VS Code. The new `export-tex` command writes editable LaTeX. Markdown supports tables, equations, project images and citations from a local bibliography.
- Added LaTeX support for quote and verbatim environments, text-mode backslash, tilde and caret commands, and setting the active ordered list counter.

## 0.1.0 - 2026-12-06

- Open PDF previews refresh when an included graphic or project font changes on disk. A manual preview shares a running save build for the same revision.
- The compiler reuses decoded graphics across page-reference layout passes, reports graphics in JSON dependencies and checks the 16 MiB entry-file limit before tokenizing.
- Updated the OpenType shaping and font-reading libraries for searchable text, ligatures and bidirectional runs.

- VS Code checks and preview rebuilds reuse verified package downloads for the current editor session. Each build still reads the current document and its project inputs.
- Added ordered CTAN registries for packages and icons. Set them with repeated `--registry` flags, `RAHUL_TEX_REGISTRIES`, or the VS Code `rahulTex.registries` setting. The default lookup can retrieve pinned style revisions from frozen archives.
- Added on-demand downloads for package styles from the frozen TeX Live 2025 final catalogue. Build and check prefer project-local and built-in packages and verify downloaded archives before reading their sources.

- Source builds, CI and release jobs now download the Rust dependencies pinned in `Cargo.lock` from crates.io. This removes the dependency source tree from the checkout.

- Removed the bundled CV icon artwork. The compiler resolves Font Awesome 5 commands from the declared package and downloads the required resources once per compilation. When a resource is unreachable, it emits a warning and renders a question mark in place of each affected icon.

- Added local class inheritance and option forwarding, parameterized definitions, integer conditionals and custom environments. Added page references, dedicated float pages, piecewise equations and PDF document properties.
- Added selectable static OpenType text fonts, contextual shaping and searchable embedded subsets. Bundled Latin Modern text renders common ligatures.
- Added checked 50-, 100-, 500- and 1,000-page PDF benchmarks with per-page text and geometry validation.

- PDFs record the compiler version and, for development builds from Git, the compiler commit. Build and check honor project `.rahul-tex-version` files. VS Code shows version mismatches in Problems and preserves the previous preview.

- The VS Code extension can refresh open PDF previews when a project input is saved. Manual builds and checks have a cancel control, and compiler errors link to Problems, CLI settings or the output log.

- Added searchable documentation with installation, first-PDF and multi-file guides, a CLI reference, and downloadable examples.

- Fixed a Windows stack overflow when reporting excessively nested LaTeX input.

- Updated source installation and VSIX packaging instructions. Release tooling now pins the patched minimatch dependency used to package the extension.
- Added a three-page table workload to the compiler benchmarks and recorded fresh build times and PDF sizes.

- Vertical skips inside paragraphs follow the line containing the command. Starred skips preserve space at page openings, and explicit skips add to paragraph spacing. Forced line breaks and table, alignment and matrix rows accept a signed extra length. Table row stretch and extra height can also be set in the preamble.
- Added offline PDF layout checks for individual elements, their interactions and multipage documents. Pull requests run the compiler suite and report changed positions, fonts, drawing operations and link destinations.

- Report and book titles, chapter headings, contents and caption lists now use class font sizes, measured line spacing and the available page area. Contents entries preserve their hierarchy, dotted leaders and page-number alignment.
- Improved paragraph wrapping with a 12-point Latin Modern text face and punctuation-aware spacing. Sections stay with the following text, and paragraph spacing carries through standard lists. Author–year bibliography entries use hanging indents.
- Long tables can start in the space left on a page. Table cells reserve room below their final baseline and spanning cells respect their specified vertical rules. Code listings keep their indentation inside centered figures and put line numbers in the margin.

- Added a tag-triggered GitHub Actions workflow that builds and tests the CLI for macOS arm64 and x64, Linux x64, and Windows x64. The draft release includes the CLI archives, the VS Code plugin and SHA-256 checksums.
- Fixed Windows path handling for graphics search directories and for VS Code diagnostics in included files.

- Added a lightweight desktop VS Code extension for `.tex` and `.rv` with live structural lint, compiler diagnostics on save, main-document selection and side-by-side PDF preview.
- Added `rahul-tex check` for read-only document validation and `--json` results with source locations and input paths for both checking and building.

- Added native two-column conference layout, contents and caption lists, page footnotes, appendix counters and top-level PDF bookmarks.
- Added paragraph and flexible-width table columns, spanning cells, multipage table headers and footers, literal listings and Java highlighting.
- Added explicit project roots for shared inputs, Latin-1 input, author–year citations, binary EPS previews and compact storage for raster graphics.

- Added project-local SVG and PDF support to `\includegraphics`. SVG paths and shapes stay sharp at any scale. Set `page=N` to include a page from a multi-page PDF with its crop, rotation, artwork and fonts.

- Added `\rotatebox` for inline text and `tabular` tables, including rotated labels in cells. `\includegraphics` now embeds grayscale, RGB and CMYK JPEGs and reuses the compressed image across placements.

- Added mid-document margin changes, saved page layouts and restoration through `geometry`. PNG graphics can now rotate by a specified angle, scale before or after rotation and use a chosen rotation origin.

- Added native support for scoped colors and mixes, literal and clickable URLs, preamble page geometry, PNG search paths and proportional scaling, trimmed `booktabs` column rules, and named math operators and text in equations.

- Added matrices, indexed roots, local BibTeX style execution, package option and dependency handling, and full-width `booktabs` rules.

- Added aligned and numbered equations, `\eqref`, stacked fractions and square roots. Numeric citations can now use local `.bib` databases with built-in `plain` and `unsrt` styles.

- Added multi-file compilation, numbered headings and lists, references, basic chapter and letter layouts, presentation frames, tables, inline bibliographies and PNG graphics. Project-local style files can define reusable macros. Added ten document fixtures shared with the compiler comparison suite.
- Reduced PDF overhead by emitting only the standard fonts and character maps used in the document.

- Pinned the Rust toolchain to 1.100.1, raised the minimum supported Rust version to match, and updated the PDF compression library to `miniz_oxide` 0.9.1.

- Added reproducible CLI benchmarks for build time and PDF size on public synthetic articles.

- Reduced PDF size by embedding used Latin Modern glyphs and compressing PDF streams.

- Improved justified paragraph wrapping with paragraph-wide break selection and offline US English hyphenation.

- Added offline Latin Modern font embedding and Font Awesome vector icons. Corrected article font sizes, line spacing, paragraph justification, and top-aligned minipage placement.

- Added article paper and type sizes, page margins, parameterized macros, styled lists and minipages, and clickable PDF links with document metadata.

- Added the standalone Rust build command for article documents in the example subset, with selectable PDF text, basic display math, and source diagnostics.

- Added project documentation, an example source file, and the first-release test plan.
