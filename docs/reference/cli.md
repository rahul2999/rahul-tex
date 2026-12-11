# Command-line reference

Markdown input and `export-tex` are available in source builds after v0.1.0. [Markdown guide](../guides/markdown.md)

## Commands

```text
rahul-tex build [--json] [--project-root <directory>] [--registry <https-url>]... <source>
rahul-tex check [--json] [--project-root <directory>] [--registry <https-url>]... <source>
rahul-tex export-tex [--] <document.md>
```

| Command | Result |
| --- | --- |
| `build` | Parses and lays out a saved `.tex`, `.rv` or `.md` file and writes a sibling PDF. On success, prints the output path. |
| `check` | Runs the parser and layout checks. On success, exits quietly and leaves the output file alone. |
| `export-tex` | Converts a UTF-8 Markdown file into a complete LaTeX document on standard output. |
| `--help` or `-h` | Prints command syntax. |
| `--version` | Prints the installed CLI version. |
| `--licenses` | Prints notices for bundled libraries, fonts and other assets. |

The main source may be up to 16 MiB, with a separate 4 MiB budget for included text. The CLI reports an input diagnostic if the main file exceeds the limit.

## Options

| Option | Use |
| --- | --- |
| `--project-root <directory>` | Allows a nested entry point to use shared inputs under the chosen project directory. |
| `--registry <https-url>` | Use a CTAN root or a frozen TeX Live archive directory for package downloads. Repeat this option to set the lookup order. |
| `--json` | Writes one JSON object to standard output for a valid build or check invocation. |
| `--` | Ends option parsing so a filename beginning with a dash can be passed as the source. |

```sh
rahul-tex build --project-root . edition/main.rv
rahul-tex check --json -- -draft.tex
```

## Package registries

Build and check accept an ordered list of HTTPS registries. For a single invocation, pass one `--registry` per mirror.

```sh
rahul-tex build --registry https://mirrors.ibiblio.org/CTAN --registry https://ctan.math.illinois.edu main.tex
```

For a persistent preference, set `RAHUL_TEX_REGISTRIES` to a comma-separated list in your shell environment. For example, in a POSIX shell:

```sh
export RAHUL_TEX_REGISTRIES="https://mirrors.ibiblio.org/CTAN,https://ctan.math.illinois.edu"
rahul-tex check main.rv
```

The command-line list takes precedence over the entire environment list. The compiler tries your registries in order, skips duplicate roots, and uses the first copy that matches the pinned size and checksum. A custom list replaces all built-in download locations. To use the defaults, omit the flags and unset the variable. By default, the CLI tries CTAN mirrors and then frozen archives for older style revisions.

Use a CTAN root for a general mirror or a URL ending in `/archive` for a frozen TeX Live package archive. Each URL must serve files directly over HTTPS. A CTAN mirror serving style bundles needs `systems/texlive/tlnet/archive/<bundle>.r<revision>.tar.xz` beneath that root. A registry serving Font Awesome assets needs the package’s `fonts/fontawesome5/` tree. For a frozen archive, place `<bundle>.tar.xz` directly in the archive directory. Only CTAN roots are queried for icon assets. To combine a live mirror and a frozen one, for example:

```sh
rahul-tex check --registry https://mirrors.ibiblio.org/CTAN --registry https://ftp.tu-chemnitz.de/pub/tug/historic/systems/texlive/2025/tlnet-final/archive main.rv
```

For a private mirror, retain the revisions required by your installed compiler. The CLI uses the same package pins with every registry. [Downloaded packages](../compatibility.md#downloaded-packages)

## Pin the compiler version

To require a particular compiler for a document project, save its exact package version in a UTF-8 file named `.rahul-tex-version` and commit the file with the sources. Use the version number from `rahul-tex --version` on its own line. For example:

```text title=".rahul-tex-version"
0.1.0
```

Both `build` and `check` start beside the main document and use the nearest pin in that directory or its parents. An explicit `--project-root` ends the search at that directory, inclusive. Without it, the search ends at the first Git repository boundary or filesystem root. A project without a pin uses the installed compiler.

A mismatch exits with code 1, identifies the pin, and reports the required and installed versions. Use a matching CLI to rebuild. The previous PDF is preserved. A pin selects a package version. Multiple development commits can share that version.

## Identify the compiler used for a PDF

Open the PDF's document properties and look for **Producer**. It contains `Rahul TeX` and the package version. For a development version such as `0.1.0-dev` built from a Git checkout, it also contains the full compiler commit when Git can resolve it. The commit identifies the compiler checkout's HEAD at build time. Local uncommitted changes are outside that identifier. Compilation works offline.

## Machine-readable output

For a successful `rahul-tex build --json hello.tex` with a single source file, the result has this shape.

```json
{"ok":true,"pdf":"hello.pdf","inputs":["hello.tex"],"diagnostics":[]}
```

A check returns `null` for `pdf`. A compilation failure returns `ok: false`, `pdf: null` and a diagnostic. File paths reflect the invocation and the files the compiler read.

## Diagnostics and exit codes

| Exit code | Meaning |
| --- | --- |
| `0` | The build or check succeeded. |
| `1` | Compilation or file I/O failed. |
| `2` | The invocation was invalid. Usage is printed on standard error. |

Diagnostics have a category, message and file. A source location includes a one-based line and column. Categories are `configuration`, `input`, `version`, `source`, `layout` and `output`. [Document compatibility and diagnostic details](../compatibility.md#checking-documents-and-reading-diagnostics)
