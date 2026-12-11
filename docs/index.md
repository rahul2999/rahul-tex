# Rahul TeX

Compile LaTeX to PDF on your own computer. Use the Rust CLI from a terminal or build and preview the same document in VS Code.
{ .intro }

[Install Rahul TeX](guides/installation.md){ .md-button .md-button--primary }
[Build your first PDF](guides/first-pdf.md){ .md-button }

## Compile a document

```sh
rahul-tex build main.tex
```

The CLI writes `main.pdf` beside the source. It accepts `.tex` and `.rv` files, resolves supported references and bibliography entries, and keeps the last successful PDF if a later build fails.

Source builds after v0.1.0 also build Markdown reports and export editable LaTeX. [Build a PDF from Markdown](guides/markdown.md)

## Work with a project

<div class="grid cards" markdown>

-   :material-file-document-multiple-outline: **Multi-file documents**

    Build from the main source when chapters, graphics and references live in different directories.

    [Set up a project](guides/projects.md)

-   :material-file-eye-outline: **Editor preview**

    Select a main document, check source as you type and open the PDF beside your editor.

    [Use VS Code](../editors/vscode/README.md)

-   :material-book-open-page-variant-outline: **LaTeX compatibility**

    Find supported classes, packages and layout commands, with examples for reports, letters and research papers.

    [Check supported features](compatibility.md)

-   :material-console: **Command line**

    Check a document, read JSON diagnostics or use the compiler in a script.

    [Read the CLI reference](reference/cli.md)

</div>
