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

Diagnostics have a category, message and file. A source location includes a one-based line and column. Categories are `input`, `source`, `layout` and `output`. [Document compatibility and diagnostic details](../compatibility.md#checking-documents-and-reading-diagnostics)
