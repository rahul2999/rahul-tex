# Command-line reference

## Commands

```text
rahul-tex build [--json] [--project-root <directory>] <source>
rahul-tex check [--json] [--project-root <directory>] <source>
```

| Command | Result |
| --- | --- |
| `build` | Parses and lays out a saved `.tex` or `.rv` file and writes a sibling PDF. On success, prints the output path. |
| `check` | Runs the parser and layout checks. On success, exits quietly and leaves the output file alone. |
| `--help` or `-h` | Prints command syntax. |
| `--version` | Prints the installed CLI version. |
| `--licenses` | Prints notices for bundled libraries, fonts and other assets. |

## Options

| Option | Use |
| --- | --- |
| `--project-root <directory>` | Allows a nested entry point to use shared inputs under the chosen project directory. |
| `--json` | Writes one JSON object to standard output for a valid build or check invocation. |
| `--` | Ends option parsing so a filename beginning with a dash can be passed as the source. |

```sh
rahul-tex build --project-root . edition/main.rv
rahul-tex check --json -- -draft.tex
```

## Pin the compiler version

To require a particular compiler for a document project, save its exact package version in a UTF-8 file named `.rahul-tex-version` and commit the file with the sources. Use the version number from `rahul-tex --version` on its own line. For example:

```text title=".rahul-tex-version"
0.1.0-dev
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

Diagnostics have a category, message and file. A source location includes a one-based line and column. Categories are `input`, `version`, `source`, `layout` and `output`. [Document compatibility and diagnostic details](../compatibility.md#checking-documents-and-reading-diagnostics)
