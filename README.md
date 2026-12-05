# Rahul TeX

Rahul TeX is a lightweight LaTeX editor and PDF compiler in development for macOS. The goal is simple: open a local document, press **⌘B**, and get a PDF beside the source.

## First release

- Open and edit existing `.tex` files with LaTeX syntax highlighting.
- Start new documents as `.rv`, Rahul TeX's extension for plain-text LaTeX. Use **Save As** to switch between `.rv` and `.tex` when sharing a document.
- Compile locally with bundled Tectonic and preview the PDF alongside the source. The engine may download packages that are missing from its local cache.
- Jump from a compiler error to the relevant source line. If a build fails, keep the last successful PDF visible and label it accordingly.

The desktop app and downloadable builds are still in development. See the [GitHub Releases page](https://github.com/rahul2999/rahul-tex/releases) for future downloads.

## Explore the repository

- [Example document](examples/hello.rv) shows what a Rahul TeX source file looks like.
- [First-release design](docs/design.md) describes the editor, compiler integration, and file format.
- [Test plan](tests/README.md) covers the first release's core workflows.
- [Contributing](CONTRIBUTING.md) describes how to propose and submit changes.
- [Security policy](SECURITY.md) explains how to report vulnerabilities privately.
- [Changelog](CHANGELOG.md) tracks user-visible changes.

Rahul TeX is licensed under the [MIT License](LICENSE).
