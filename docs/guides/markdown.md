# Build a PDF from Markdown

Markdown support is available in source builds after v0.1.0. Use UTF-8 text for the source and build the CLI from this checkout. [Build from source](installation.md#build-from-source)

## Build, check or export

From the repository root, try the [sample report](../../examples/markdown/report.md) and its [bibliography](../../examples/markdown/references.bib).

```sh
rahul-tex check examples/markdown/report.md
rahul-tex build examples/markdown/report.md
rahul-tex export-tex examples/markdown/report.md > examples/markdown/editable.tex
```

The build writes `report.pdf` beside the Markdown source. It converts in memory and preserves the last successful PDF if compilation fails. The check validates the layout without writing an output file. Both commands support the same project root, version pins and JSON diagnostics as LaTeX inputs.

`export-tex` writes a complete LaTeX article to standard output. Choose a new filename when redirecting the output because the shell replaces an existing file. Keep the exported file beside its inputs, or set the same project root when compiling it. Edit the exported file to customize the document class, packages and layout.

## Write a report

| Markdown | PDF output |
| --- | --- |
| Headings | The first three levels become unnumbered section headings. Deeper headings appear in bold. |
| Paragraphs, emphasis and links | Bold, italic, inline code and explicit line breaks. Web, email and telephone links are clickable. Relative links and fragment links retain their label. |
| Lists and block quotes | Ordered, bulleted and nested lists, text task markers and indented quotations. |
| Pipe tables | A bold header row and left, center or right column alignment from the separator row. |
| Fenced or indented code | Monospaced text with line breaks and indentation. Language labels are accepted. |
| Images | Use a project-relative path such as `![Response times](figures/times.png)`. Images occupy their own paragraph. |
| Equations | Use `$x^2$` inline and `$$…$$` for display. Fractions, roots, subscripts, superscripts and basic named operators are supported. |
| Citations | Write `[@method]` or `[@method; @survey]`. Put the entries in `references.bib` beside the source or under the chosen project root. The compiler adds numbered citations and a bibliography. |

Markdown prose escapes LaTeX characters automatically. You can write `R&D` or `100%` directly. Raw HTML appears as literal text. Keep document-level LaTeX commands in an exported `.tex` file. Font coverage and page layout follow the [compiler’s supported features](../compatibility.md).

## Preview in VS Code

With the CLI and extension from this checkout, open the saved `.md` file and run **Rahul TeX: Build and Preview**. Markdown keeps its usual syntax highlighting. Run **Rahul TeX: Check Document** to see compiler diagnostics in Problems. Unrelated Markdown files don’t trigger background builds when saved.
