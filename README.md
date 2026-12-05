# Rahul TeX

Rahul TeX is a planned standalone Rust CLI with its own compiler for LaTeX-to-PDF builds. Use it directly in a terminal or through a VS Code extension that builds and previews the PDF beside your source.

## Planned usage

```sh
rahul-tex build report.tex
rahul-tex build notes.rv
```

A `.rv` file contains ordinary LaTeX, just like a `.tex` file. Both use the compiler built into Rahul TeX, with no separate TeX installation. The first release will support a documented subset of LaTeX. By default, the CLI writes the PDF beside the source with the same base name, such as `notes.pdf`. In VS Code, **Rahul TeX: Build and Preview** will run the same CLI and show the generated PDF.

The CLI and extension are in planning. Downloadable builds will be available through [GitHub Releases](https://github.com/rahul2999/rahul-tex/releases).

## Explore the repository

- [Example document](examples/hello.rv) shows what a Rahul TeX source file looks like.
- [Design](docs/design.md) defines what ships first and what follows, including Overleaf ZIP import, GitHub integration, diagnostics, and platform support.
- [Test plan](tests/README.md) covers the core workflows.
- [Release guide](docs/releases.md) describes tag-triggered builds.
- [Contributing](CONTRIBUTING.md) describes how to propose and submit changes.
- [Security policy](SECURITY.md) explains how to report vulnerabilities privately.
- [Changelog](CHANGELOG.md) tracks user-visible changes.

Rahul TeX is licensed under the [MIT License](LICENSE).
