# Rahul TeX

Rahul TeX is a standalone Rust CLI that compiles a small subset of LaTeX to selectable-text PDFs. Both `.tex` and `.rv` use the same compiler. It runs offline and has no external TeX engine or package dependencies.

## Build and run

From the repository root, with a current stable Rust toolchain installed:

```sh
cargo build --release --locked --offline
./target/release/rahul-tex build examples/hello.tex
./target/release/rahul-tex build examples/hello.rv
```

Each command writes `examples/hello.pdf`. Pass another source path to write a PDF beside that file. Build errors go to standard error and return a nonzero exit code. A failed build preserves the previous PDF.

## Supported LaTeX

- An `article` document with `\begin{document}` and `\end{document}`.
- Printable ASCII text, blank-line paragraphs, `%` comments, and unnumbered `\section*{...}` headings.
- `\texttt{...}` for monospace text, `\LaTeX{}` for the word “LaTeX”, and escaped `%`, `$`, `#`, `&`, `_`, and braces.
- Display math inside `\[` and `\]` with letters, digits, decimal points, parentheses, basic arithmetic symbols, and alphanumeric superscripts such as `c^2` and `x^{12}`.

Text wraps and paginates on US Letter pages using standard PDF fonts. Packages, custom macros, Unicode typesetting, and the VS Code extension are future work. Run `cargo test --locked --offline` for the CLI regression tests.

## Explore the repository

- [Example document](examples/hello.rv) shows what a Rahul TeX source file looks like.
- [Design](docs/design.md) defines what ships first and what follows, including Overleaf ZIP import, GitHub integration, diagnostics, and platform support.
- [Test plan](tests/README.md) covers the core workflows.
- [Release guide](docs/releases.md) describes tag-triggered builds.
- [Contributing](CONTRIBUTING.md) describes how to propose and submit changes.
- [Security policy](SECURITY.md) explains how to report vulnerabilities privately.
- [Changelog](CHANGELOG.md) tracks user-visible changes.

Rahul TeX is licensed under the [MIT License](LICENSE).
