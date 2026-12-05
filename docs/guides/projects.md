# Build a multi-file project

Build the entry point containing `\documentclass`. Included chapters, local packages, bibliography files and graphics are read during the same build.
{ .intro }

## Include a chapter

Create the following two files.

```latex title="main.tex"
\documentclass[11pt]{report}
\begin{document}
\input{chapters/introduction}
\end{document}
```

```latex title="chapters/introduction.tex"
\chapter{Introduction}
The survey begins at the north station.
```

From the project directory, run the build command.

```sh
rahul-tex build main.tex
```

Open `main.pdf` beside the entry point. Use `\input` to insert material at the current location. Use `\include` when the included material should start and end at a page boundary.

## Use a shared project root

Suppose the main file is under `edition/` and the chapters are in a sibling directory.

```text
survey/
├── chapters/
│   └── introduction.tex
└── edition/
    └── main.tex
```

Keep `\input{chapters/introduction}` in `edition/main.tex`. Run the build from `survey/`.

```sh
rahul-tex build --project-root . edition/main.tex
```

The compiler searches beside the main document first and then under the selected project root. The output is `edition/main.pdf`.

## Find an error in an included file

Run `rahul-tex check --json --project-root . edition/main.tex`. For a source error, inspect the file, line and column in `diagnostics`. The `inputs` array identifies the source and bibliography files read during parsing. [CLI result format](../reference/cli.md#machine-readable-output)
