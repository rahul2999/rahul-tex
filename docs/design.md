# Compiler design and roadmap

Rahul TeX builds saved LaTeX sources directly from a directory or Git checkout. The CLI owns parsing, macro handling, layout, pagination and PDF output. Vendored libraries handle individual tasks such as decoding images and reading embedded PDF pages. Compilation runs locally. A compilation fetches optional icon resources on first use, verifies their checksums and reuses them in memory across layout passes. An unavailable resource produces a question-mark placeholder. OpenType text uses Rustybuzz for glyph shaping and embeds a subset of the chosen face in the PDF. System font discovery runs only when a document explicitly selects a system family. Page references use the final layout of their label targets and repeat layout when displayed page numbers change.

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
