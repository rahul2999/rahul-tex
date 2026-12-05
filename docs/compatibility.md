# Document compatibility

Rahul TeX compiles ordinary LaTeX in either a `.tex` or a `.rv` file. It implements selected commands in Rust and ships the fonts and libraries needed to build the supported documents offline. Each link below opens an original source document that the CLI can build.

| Document | Implemented and tested | Known gaps |
| --- | --- | --- |
| [Article](../tests/fixtures/documents/article.tex) | Title and author blocks, explicit dates, numbered and starred headings through subsubsection, nested numbered lists, forward and backward number references | Contents pages, running heads, page references, hyperlinks on internal references |
| [Report](../tests/fixtures/documents/report.tex) | Chapters, section counters, page numbers, preamble inputs, nested body inputs and page breaks around included files | Selective builds with `\includeonly`, auxiliary files, per-chapter bibliography |
| [Book](../tests/fixtures/documents/book.tex) | Chapter numbering, odd-page chapter openings and page numbers. The `openany` and `oneside` options permit consecutive chapter pages | Front and back matter, indexes, mirrored type areas, running heads |
| [Research paper](../tests/fixtures/documents/paper.tex) | Inline math in dollar signs or `\(…\)`, display math in `\[…\]`, single alphanumeric superscripts or subscripts, explicit bibliography entries and numeric citations | Fractions, matrices, simultaneous upper/lower scripts, equation numbering, external bibliography databases and styles |
| [CV](../tests/fixtures/documents/cv.tex) | Styled text, unnumbered headings, bullet lists and clickable external links. Separate CLI tests cover minipages and the bundled fonts and icons | Custom CV classes, arbitrary installed fonts, general Unicode shaping |
| [Letter](../tests/fixtures/documents/letter.tex) | Sender and recipient addresses, explicit date, salutation, body, closing and signature. Each letter starts a new page | Mailing labels, enclosure and copy lists, custom letterhead |
| [Slides](../tests/fixtures/documents/slides.tex) | Basic Beamer title pages and titled frames in 4:3 or 16:9 format. A frame that exceeds one page produces a build error | Themes, overlays, navigation bars, notes and automatic frame splitting |
| [Data sheet](../tests/fixtures/documents/data.tex) | Block `tabular` with left, centered and right-aligned columns, inline cell styles and horizontal rules, including inside `center` | Paragraph-width columns, multirow or multicolumn cells, floating tables, multipage tables |
| [Local template](../tests/fixtures/documents/template.tex) | A project-local `.sty` file can declare its package and format, load supported dependencies and define macros. Repeated loads run once | Custom document classes, option processing and general-purpose package execution |
| [Illustrated document](../tests/fixtures/documents/graphics.tex) | Static PNG images with transparency, natural size or a single width or height. Repeated uses share the pixel data in the PDF | JPEG, SVG, PDF inclusion, floating figures, captions, cropping, rotation and color-profile handling |

## Source files and graphics

Use braced literal paths relative to the main document's directory. `\input{parts/settings}` reads `parts/settings.tex`. An explicit `.rv` extension also works. `\input` inserts the source at the point of use. `\include` starts and ends the included text at a page boundary. Errors in included source identify its file, line and column. Duplicate labels, unresolved references and missing files fail the build and preserve the previous PDF.

Load a project-local style with `\usepackage{field-notes}` and place `field-notes.sty` next to the main document. Give each local package its own declaration without options. Local styles share the supported preamble syntax with the main source.

Input files must resolve inside the project directory. Per build, the compiler permits up to 4 MiB of included text, 4,095 file inclusions and 64 active source files including the main document. Nest chapters with `\input` inside `\include`.

For an image, load `graphicx` and put `\includegraphics[width=0.5\linewidth]{parts/signal.png}` in its own paragraph. A static PNG can use grayscale, RGB, a palette or an alpha channel. Samples are normalized to eight bits per component. Each file and its decoded pixels must fit within 32 MiB each, with 64 MiB of decoded images per build. Widths, heights and path resolution also work inside centered blocks. A document can ship its PNGs alongside its sources.

## How to interpret the comparisons

The [document checks](../benchmarks/documents.py) build the same ten sources with Rahul TeX, pdfLaTeX and Tectonic. They check the expected body text in page order, reference and citation values, page count, slide dimensions, the CV's external link, and the raster image and transparency mask. Rust integration tests also compile every source as both file types and compare the resulting PDFs byte for byte. Margins, fonts, whitespace and class styling can differ across engines.

The broader compatibility targets have different foundations. pdfLaTeX runs the LaTeX format on pdfTeX with the classes, fonts and packages installed in a TeX distribution. Tectonic uses a XeTeX-derived engine, a versioned resource bundle, native Unicode/OpenType support and automatic TeX and BibTeX reruns. A package can implement its own language using TeX macros and primitives. Full package compatibility requires those execution semantics as well as the commands visible in a document.

Important unimplemented areas include general macro expansion and conditionals, loading custom document classes and executing arbitrary style files, multilingual shaping, advanced mathematics, float placement and bibliography processing. The CLI runs with shell escape disabled. The [benchmark guide](../benchmarks/README.md) describes the measured workloads and reference tool versions.

## Additional reference checks

These probes used pdfTeX 1.40.29 with TeX Live 2026 and Tectonic 0.17.0 with its cached bundle. A successful citation probe required the reference number and bibliography text to appear in the extracted PDF.

| Source feature | Rahul TeX | pdfLaTeX | Tectonic |
| --- | --- | --- | --- |
| Local `.sty` defining an ordinary `\newcommand` | Passed | Passed | Passed |
| `amsmath` aligned equations containing a fraction and a square root | Unsupported package | Passed | Passed |
| A `.bib` database with the `plain` bibliography style | Unsupported command | Passed with BibTeX and reruns | Passed with automatic processing |
| `fontspec` selecting a Latin Modern OpenType file and printing accented text | Unsupported package | Engine rejected `fontspec` | Passed |
