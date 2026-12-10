# Rahul TeX

Rahul TeX compiles LaTeX documents to PDF on your computer. Run the standalone Rust CLI from a terminal, or use it in VS Code for linting and side-by-side preview. Both `.tex` and `.rv` contain ordinary LaTeX and use the same compiler. The executable includes its standard fonts and graphics readers. When a document requests a package, the CLI checks for a local style and built-in support, then downloads the matching style from a pinned TeX Live catalogue. Standalone builds keep downloaded packages in memory for one compilation. VS Code also reuses verified downloads during the editor session. [Package support](docs/compatibility.md#downloaded-packages)

Read the [documentation](https://rahul2999.github.io/rahul-tex/) or follow the [installation guide in this checkout](docs/guides/installation.md).

## Download Rahul TeX

[Rahul TeX v0.1.0](https://github.com/rahul2999/rahul-tex/releases/tag/v0.1.0) is the first stable release. Download the CLI for your platform.

- macOS — [Apple Silicon](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/rahul-tex-0.1.0-macos-arm64.tar.gz) or [Intel](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/rahul-tex-0.1.0-macos-x64.tar.gz)
- [Linux x64 (glibc)](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/rahul-tex-0.1.0-linux-x64.tar.gz)
- [Windows x64](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/rahul-tex-0.1.0-windows-x64.zip)

For linting and PDF preview in VS Code, install the [VS Code extension (.vsix)](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/rahul-tex-0.1.0.vsix) alongside the CLI. Use [SHA256SUMS](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/SHA256SUMS) to verify your downloads.

## Build and run

To build the CLI from source, install Git and rustup. Linux builds also require pkg-config and OpenSSL development headers. Run these commands in a terminal.

```sh
git clone https://github.com/rahul2999/rahul-tex.git
cd rahul-tex
rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy
cargo install --path . --locked
rahul-tex build examples/hello.tex
```

The last command prints `examples/hello.pdf`. Open it in any PDF viewer. Building [hello.rv](examples/hello.rv) produces the same PDF. Cargo installs the executable in its bin directory. With rustup’s defaults this is `~/.cargo/bin` on macOS and Linux or `%USERPROFILE%\.cargo\bin` on Windows. Add that directory to PATH if the shell cannot find `rahul-tex`.

To run from a checkout, use `cargo build --release --locked`. The executable is `target/release/rahul-tex` on macOS and Linux or `target\release\rahul-tex.exe` on Windows. On the first build, Cargo downloads the dependencies pinned in `Cargo.lock` from crates.io and caches them for later builds.

## Build or check a project

Source builds after v0.1.0 can also compile Markdown to PDF or export an editable LaTeX article. [Write a report in Markdown](docs/guides/markdown.md)

| Task | Command |
| --- | --- |
| Write a PDF beside the main source | `rahul-tex build main.rv` |
| Build a Markdown report (source build) | `rahul-tex build report.md` |
| Export editable LaTeX (source build) | `rahul-tex export-tex report.md > editable.tex` |
| Check saved source, references and page layout | `rahul-tex check main.tex` |
| Build a nested entry point using shared files under the current directory | `rahul-tex build --project-root . edition/main.tex` |
| Read machine-readable diagnostics | `rahul-tex check --json main.tex` |
| Show the version, command syntax or bundled asset licenses | `rahul-tex --version`, `rahul-tex --help`, `rahul-tex --licenses` |

For a LaTeX project, point the CLI at the document containing `\documentclass`. A build replaces the sibling PDF only after successful compilation. A failed build preserves the last successful output. For automation, exit codes are `0` for success, `1` for compilation or I/O failure, and `2` for invalid invocation. [Diagnostic fields and project paths](docs/compatibility.md#checking-documents-and-reading-diagnostics)

Use a `.rahul-tex-version` file to require an exact compiler version for a project. Every PDF records its compiler version in **Producer**, including the Git commit for development builds when available. [Version pins and PDF metadata](docs/reference/cli.md#pin-the-compiler-version)

## VS Code

Install the extension from a VSIX in desktop VS Code, then open the folder containing your source. Run **Rahul TeX: Build and Preview** to show the PDF beside the editor. The extension highlights LaTeX, checks syntax as you type, and sends compiler diagnostics to Problems on save. Use **Rahul TeX: Select Main Document** when editing included chapters. The extension uses the CLI on the extension host’s PATH or the executable set in `rahulTex.executablePath`. [Build the VSIX, install it and configure the editor](editors/vscode/README.md)

## Document compatibility

Rahul TeX implements a defined subset of LaTeX. The following sources are small enough to try before building a larger project.

| Document | Features exercised |
| --- | --- |
| [Report](tests/fixtures/documents/report.tex) | Chapters, included files and references |
| [Research paper](tests/fixtures/documents/research.tex) | Aligned equations, fractions, roots and a local bibliography |
| [Tables and packages](tests/fixtures/documents/packages.tex) | Column rules, color, paper geometry and graphics |
| [Vector graphics](tests/fixtures/documents/vectors.tex) | SVG artwork and selected pages from a PDF |
| [Letter](tests/fixtures/documents/letter.tex) and [slides](tests/fixtures/documents/slides.tex) | Address and signature layout, title pages and frames |

Local classes and style files can process options, define macros and reuse supported classes and packages. Documents can select a static OpenType text font, reference physical pages and place figures on dedicated float pages. Templates that rely on arbitrary TeX primitives or package code can still exceed the supported subset. [Supported features, examples and known gaps](docs/compatibility.md)

Starting with the first published release, upgrades must preserve supported documents, CLI scripts and VS Code workflows. [Backward compatibility policy](docs/compatibility.md#backward-compatibility)

## Project resources

- [Benchmarks](benchmarks/README.md) report end-to-end build times, throughput and checked PDF output from short articles through 1,000-page survey volumes.
- [Tests](tests/README.md) explain how to check the positions of elements in the emitted PDF.
- [Contributing](CONTRIBUTING.md) covers development setup, verification and pull requests.
- [Design and roadmap](docs/design.md), [release procedure](docs/releases.md) and [changelog](CHANGELOG.md) describe project direction and distribution.
- [Security policy](SECURITY.md) explains how to report a vulnerability privately.

Rahul TeX code is available under the [MIT License](LICENSE). Run `rahul-tex --licenses` for bundled font, hyphenation and library notices.
