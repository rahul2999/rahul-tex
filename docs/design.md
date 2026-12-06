# Compiler design and roadmap

Rahul TeX builds saved LaTeX sources directly from a directory or Git checkout. The CLI owns parsing, macro handling, layout, pagination and PDF output. Rust libraries handle individual tasks such as decoding images and reading embedded PDF pages. Compilation runs locally. For packages, the compiler looks for a project-local style, then a built-in implementation, then an entry in the frozen TeX Live catalogue. It verifies the archive size and SHA-512 digest before reading style sources into memory. All layout passes share the same downloads. VS Code gives its compiler processes a private temporary directory for verified package bytes. The CLI partitions it by the ordered registry configuration and verifies each entry against the embedded pin on reuse. Font Awesome uses separate checksummed icon resources. An unavailable resource produces a question-mark placeholder. OpenType text uses HarfRust for glyph shaping and read-fonts for metrics. The PDF embeds a searchable subset of the chosen face. System font discovery runs only when a document explicitly selects a system family. Page references use the final layout of their label targets and repeat layout when displayed page numbers change. These passes share decoded graphics within a build. The next compilation reads project assets again.

The embedded package index records style paths, bundle revisions, compressed sizes and SHA-512 digests. It also identifies the source catalogue by SHA-256 and records its frozen repositories. With default settings the CLI requests revision-specific archives from CTAN first and then tries the frozen repositories. [Registry configuration](reference/cli.md#package-registries)

Run `python3 tools/prepare-package-index.py` to reproduce the checked-in index, or supply a local copy of its `texlive.tlpdb.xz` as the positional argument. To adopt new package pins, run `python3 tools/prepare-package-index.py --refresh <frozen-tlnet-url> [<additional-frozen-tlnet-url> ...]`. Supply repository roots containing both the catalogue and retained bundle archives. The tool checks that the frozen catalogues agree and their package pins match a current CTAN mirror before replacing the index. Commit the regenerated index with its tests. [TeX Live 2025 final catalogue](https://ftp.tu-chemnitz.de/pub/tug/historic/systems/texlive/2025/tlnet-final/tlpkg/texlive.tlpdb.xz)

## Current implementation

| Stage | Responsibility |
| --- | --- |
| [CLI](../src/main.rs) | Parse arguments, run `check` or `build`, return diagnostics and replace the output after a successful write. |
| [Input](../src/input.rs) and [document setup](../src/article.rs) | Locate project files, tokenize sources, resolve class and package options, and configure fonts and page geometry. |
| [Parser](../src/parser.rs) and [structure](../src/structure.rs) | Build document blocks and resolve references, citations, captions and numbering. |
| [Layout](../src/layout.rs) | Measure text and math, wrap paragraphs, size tables, place figures and footnotes, and paginate the document. |
| [PDF writer](../src/pdf.rs) | Encode text, embedded resources, drawing operations, links and destinations into the final PDF. |
| [VS Code extension](../editors/vscode) | Lint the active buffer, run the CLI for diagnostics and builds, and optionally refresh open previews when project inputs are saved. |

The public commands and examples are in the [README](../README.md#build-or-check-a-project). The [compatibility guide](compatibility.md) records supported constructs and limitations. The [layout tests](../tests/README.md#pdf-layout-tests) check coordinates and reading order in actual CLI output. The [release workflow](releases.md) tests packaged CLI binaries and the VSIX when a version tag points to a commit on main.

## Planned work

| Area | Intended behavior |
| --- | --- |
| Source ZIP import and export | Import an archive into a new directory, validate entry paths and size limits, and identify candidate main files. Export selected source and assets for sharing. |
| CLI options and diagnostics | Add an output directory option and a local `doctor` command for installation and resource checks. |
| Document CI examples | Provide a copyable workflow that verifies a pinned CLI download, builds a project and uploads its PDF. |
| Editor builds and navigation | Detect edits made outside VS Code and support two-way source/PDF navigation. |
| Collaboration and distribution | Extend project setup and Git workflows in the editor. Verify additional installers and distribution channels. |
| Compiler coverage | Expand macro, class, font, math and package support as each change acquires fixtures and measurable layout tests. |

Contributors can use the [test plan](../tests/README.md) to distinguish existing regression coverage from acceptance criteria for future features.
