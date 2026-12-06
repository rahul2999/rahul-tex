# Document compatibility

Rahul TeX compiles ordinary LaTeX in either a `.tex` or a `.rv` file. It implements selected commands in Rust and ships the standard text fonts and downloads optional icon fonts for the current compilation.

## Backward compatibility

The first published release establishes the compatibility baseline. Every later release, including 0.x and future major versions, must preserve the documented behavior of every earlier published release. Features added in a later release carry the same promise from the release that introduces them.

- **Documents and PDFs.** Existing sources that use supported commands, packages and project files must still compile without edits. Preserve their content and documented layout, including explicit spacing, page breaks, references and links. PDF bytes can change as compiler metadata, compression or internal encoding evolves.
- **CLI and scripts.** Existing commands and flags keep their meanings and defaults, including output paths and exit codes. Existing JSON fields keep their names, types and meanings so scripts can continue reading them. An exact `.rahul-tex-version` pin continues to require the named compiler. To try a newer compiler on a pinned project, update the pin deliberately. [Version pin reference](reference/cli.md#pin-the-compiler-version)
- **VS Code.** Existing command IDs, settings and their defaults must keep working. Users can upgrade the CLI and extension independently. An extension feature that needs a newer CLI must leave existing build, check and preview workflows usable with an earlier supported CLI.

Introduce a change that would break an existing workflow as an opt-in, and keep the released behavior as the default. For example, a new flag can select a different output directory while existing build commands continue to write the PDF beside the source. If a name is deprecated, document its replacement and keep the old name working.

## Supported documents

Each link below opens an example that the CLI can build.

| Document | Implemented and tested | Known gaps |
| --- | --- | --- |
| [Article](../tests/fixtures/documents/article.tex) | Title and author blocks, explicit dates, numbered and starred headings through subsubsection, nested numbered lists, forward and backward number references | Running heads and hyperlinks on ordinary number references |
| [Report](../tests/fixtures/documents/report.tex) | Chapters, section counters, page numbers, preamble inputs, nested body inputs and page breaks around included files | Selective builds with `\includeonly`, auxiliary files, per-chapter bibliography |
| [Book](../tests/fixtures/documents/book.tex) | Chapter numbering, odd-page chapter openings and page numbers. The `openany` and `oneside` options permit consecutive chapter pages | Front and back matter, indexes, custom page styles and running heads |
| [Research paper](../tests/fixtures/documents/paper.tex) | Inline math in dollar signs or `\(…\)`, display math in `\[…\]`, superscripts and subscripts, explicit bibliography entries and numeric citations | General math symbol and font coverage |
| [Equations and citations](../tests/fixtures/documents/research.tex) with a [.bib database](../tests/fixtures/documents/parts/sources.bib) | Aligned and numbered equation rows, forward equation references, nested fractions and square roots, citations and a generated numeric bibliography | Custom equation tags, BibLaTeX/Biber |
| [Matrix and package example](../tests/fixtures/documents/matrix.tex) | Two matrix layouts, indexed roots, package dependencies and options, full-width table rules and a [custom bibliography style](../tests/fixtures/documents/parts/field-order.bst) that sorts by title and labels citations by year | General arrays, arbitrary TeX output from bibliography styles |
| [Package example](../tests/fixtures/documents/packages.tex) | Landscape A5, colored text and a clickable URL, trimmed column rules, a named math operator, text in display math and a PNG scaled to fit two bounds | Arbitrary named link targets and mathematical limits on starred operator declarations |
| [CV](../tests/fixtures/documents/cv.tex) | Styled text, unnumbered headings, bullet lists and clickable external links. Separate CLI tests cover minipages and bundled text fonts and icons from the document’s declared package | Templates requiring unsupported class primitives, variable fonts and full multilingual typography |
| [Letter](../tests/fixtures/documents/letter.tex) | Sender and recipient addresses, explicit date, salutation, body, closing and signature. Each letter starts a new page | Mailing labels, enclosure and copy lists, custom letterhead |
| [Slides](../tests/fixtures/documents/slides.tex) | Basic Beamer title pages and titled frames in 4:3 or 16:9 format. A frame that exceeds one page produces a build error | Themes, overlays, navigation bars, notes and automatic frame splitting |
| [Data sheet](../tests/fixtures/documents/data.tex) | Block `tabular` with left, centered and right-aligned columns, inline cell styles and horizontal rules, including inside `center` | Decimal-aligned columns and arbitrary column type definitions |
| [Local template](../tests/fixtures/documents/template.tex) | A project-local `.sty` file can declare its package and format, load supported dependencies and define macros. Repeated loads run once | Arbitrary TeX primitives and general-purpose package execution |
| [Signal plates](../tests/fixtures/documents/plates.tex) | Four pages with different margins, named layout reuse, rotations in both directions, ordered scaling, centered images and continuous page numbers | Layout changes within a minipage, custom paper sizes mid-document |
| [Harbor signal card](../tests/fixtures/documents/signals.tex) | Inline angled text, a sideways `tabular` with vector rules and a progressive JPEG placed at two sizes | Paragraphs and page breaks inside rotated boxes, EXIF auto-orientation, ICC color management |
| [Illustrated document](../tests/fixtures/documents/graphics.tex) | Static PNG images with transparency, natural size or an explicit width or height. The package example also checks proportional scaling to fit both bounds. Repeated uses share the pixel data in the PDF | General top and bottom float placement, user-specified trimming and color-profile handling |
| [Harbor entrance](../tests/fixtures/documents/vectors.tex) | A vector SVG with reusable buoys and selectable text, followed by two cropped PDF pages with different internal rotations | SVG gradients, filters, stylesheets and external assets, PDF page annotations and interactive forms |

## Text, classes and packages

Both file extensions use the same class options, command syntax and package search rules. An article defaults to 12 pt on US Letter. Use an explicit class option for a different body size and `\geometry` for margins and paper dimensions. Blank lines start paragraphs. Commands such as `\textbf`, `\textit`, `\emph`, `\texttt` and scoped size declarations change the surrounding text. The compiler supports common accented Latin letters, typographic quotes and dashes, and US English hyphenation.

Reports, books and documents that load `lmodern` embed the Latin Modern faces used in the document. Other articles use standard PDF fonts by default. Bundled Latin Modern text composes common `ff`, `fi`, `fl`, `ffi` and `ffl` ligatures. Copying or searching the PDF preserves the letters.

Load `fontspec` to select a text face.

~~~tex
\usepackage{fontspec}
\setmainfont{Latin Modern Roman}
~~~

Use a project-relative filename such as `\setmainfont{fonts/body.otf}` for reproducible builds. Named families use the available regular, bold, italic and bold italic faces. Latin Modern Roman is bundled. Other family names depend on the machine. Selecting a single file uses that face for these styles. The compiler embeds a searchable subset of static TrueType and CFF outlines. For text outside the bundled Latin repertoire, choose a face that contains the required glyphs. The compiler shapes the selected font, including ligatures and contextual Arabic letters, and orders mixed-direction words within a line. Font coverage, script-specific line breaking and math typesetting have separate limits. Variable fonts and advanced selection options remain unsupported.

### Local classes, macros and environments

A project-local `.cls` can declare options, forward them with `\PassOptionsToClass`, and inherit from another local class or a supported built-in class through `\LoadClass` or `\LoadClassWithOptions`. The CLI reports cycles and includes the resolved classes in its JSON input list. Only supported commands can run inside class and style files.

The definition `\def\pair#1,#2;{#1 and #2}` takes two delimited arguments. Definitions inside a group are local to that group. Integer conditionals accept signed decimal operands, `<`, `=` or `>`, and nested branches, as in `\ifnum 3>2 yes\else no\fi`. `\newenvironment` supports arguments, an optional first-argument default and begin/end code.

To set PDF document properties, use `\pdfinfo{/Title (Survey) /Subject (Field readings)}`. Supported keys are Title, Author, Subject, Keywords and Creator. The producer field records the compiler version.

## Checking documents and reading diagnostics

`rahul-tex check <source>` parses, resolves references and lays out the document without writing a PDF. `check` accepts the same `--project-root` as `build`. Use `--` before a source path that starts with a dash.

Add `--json` to either command to print one JSON object on standard output. A successful result has `ok: true`, an empty `diagnostics` array, and a `pdf` path for a build or `null` for a check. The `inputs` array lists the project version pin when present, along with the source, class, package, bibliography and project font files read during compilation, including on a partial parse. These paths let editors associate chapters with their main document. Compiler logs go to standard error.

A compilation error exits with code 1 and returns `ok: false`, `pdf: null` and a diagnostic with `file`, `message` and `category` (`input`, `version`, `source`, `layout` or `output`). Source locations include one-based `line` and `column`, counting Unicode scalar values. A successful command exits with code 0. Invalid CLI arguments print usage on standard error and exit with code 2.

## Source files and graphics

Use braced literal paths relative to the main document's directory. `\input{parts/settings}` reads `parts/settings.tex`. An explicit `.rv` extension also works. `\input` inserts the source at the point of use. `\include` starts and ends the included text at a page boundary. Errors in included source identify its file, line and column. Duplicate labels, unresolved references and missing files fail the build and preserve the previous PDF.

When the entry point sits below a shared project directory, run `rahul-tex build --project-root . edition/main.rv` from that directory. The compiler looks beside the entry point first and then under the selected root. Resolved inputs must stay inside the root. UTF-8 is the default encoding. An explicit `\usepackage[latin1]{inputenc}` also accepts ISO-8859-1 source bytes. Glyph coverage includes common accented Latin letters and typographic punctuation.

### Reports, tables and listings

Reports and books default to a separate title page with a hidden page number. Standard articles, reports and books accept the `titlepage` and `notitlepage` options. In one-sided documents, numbering restarts after a separate title page. Chapter openings, including the bibliography and generated lists, use the class size and line spread. Reports and books use bundled Latin Modern faces, including the 12-point roman design. Paragraph leading follows the font size in effect at the paragraph break. Built-in author–year bibliography entries use hanging indents.

Use `\tableofcontents`, `\listoffigures` and `\listoftables` to generate lists with page numbers during compilation. The lists indent entries by level, wrap long titles with a hanging indent, and align page numbers at the right margin. `\pagenumbering{roman}`, `{Roman}` and `{arabic}` begin new numbering sections. `\appendix` switches the top-level counter to letters. `hyperref` adds clickable list entries and supports top-level `\pdfbookmark[0]{Title}{key}` outlines. `\thispagestyle{empty}` hides the current page number.

Place a `\caption[Short title]{Full title}` and a subsequent `\label` inside `figure` or `table`. In single-column documents, `[p]` and `[!p]` queue figures and tables on dedicated float pages. `\clearpage` flushes the queue. Other placement combinations keep figures and tables in source order. Use `\pageref{key}` to print the page number of a label, including forward references and Roman-numbered pages. `\footnote{...}` reserves space at the bottom of the page that contains its marker. Split `\footnotemark` and `\footnotetext` commands are available. Cross-references inside footnotes remain a limitation.

| Construct | Supported behavior |
| --- | --- |
| `tabular` and `tabularx` | `l`, `c`, `r`, `p{width}` and `m{width}`, vertical rules, `\cline`, `\multicolumn` with `l`, `c` or `r`, and positive `\multirow` spans. `X` columns share the available width in `tabularx`. |
| `longtable` | Whole rows across pages, including the space remaining above the first page break, with distinct first and repeated headers and regular and final footers. A row span must fit within one section and one page. |
| `adjustbox` | `minipage=<width>` gives block content a fixed line width. Add `center` to center that box. |
| `minted` | Literal ASCII text and native Java highlighting, with optional `linenos` and `frame=lines`. Source lines retain their indentation, including in centered figures. Long lines can extend into the margin. Shell escape stays disabled. |
| `dirtree` and inline circles | Depth-numbered directory trees and a single `\tikz\draw` or `\tikz\fill` circle path. General TikZ paths remain unsupported. |
| `IEEEtran` with `conference` | Native two-column layout, a title spanning both columns, author and affiliation blocks, abstract and keywords. Publisher-specific class internals, conference-column footnotes and full publisher styling remain gaps. |

### Loading packages

Use `\usepackage{field-notes}` for `field-notes.sty` next to the main file, or `\usepackage{parts/survey-math}` for a file in a subdirectory. Comma-separated names load from left to right. Dependencies declared with `\RequirePackage` run before the calling file resumes. A repeated request can reuse the choices made on the first load. Conflicting options produce a diagnostic.

Local packages can use `\newcommand`, `\renewcommand` and `\providecommand`, including private command names containing `@`. Use `\DeclareOption` and `\ExecuteOptions` for named options and defaults. `\ProcessOptions` uses declaration order and `\ProcessOptions*` uses request order. A wildcard handler can forward `\CurrentOption` with `\PassOptionsToPackage`. `\RequirePackageWithOptions` forwards the current package's requested options. [Example package](../tests/fixtures/documents/parts/survey-names.sty)

### Downloaded packages

For each `\usepackage` or `\RequirePackage`, both `build` and `check` look for a project-local `.sty` first, then a built-in package, then a style in the frozen TeX Live 2025 final catalogue. The catalogue maps style names to their distribution bundles. For example, this document downloads `sgmlcmpt.sty` from the `jknapltx` bundle and uses its macros.

```tex
\documentclass{article}
\usepackage{sgmlcmpt}
\begin{document}
Research \amp{} Development: $1 \lt 2$.
\end{document}
```

Each compilation requests the pinned bundle revision from CTAN over HTTPS, checks its size and SHA-512 digest, and reuses the verified bundle across layout passes. With the default settings, a frozen copy supplies revisions that CTAN mirrors have retired. You can choose the registries and their lookup order for styles and icons. [Registry configuration](reference/cli.md#package-registries)

Package options, nested dependencies and repeated requests follow the same rules as local styles. A downloaded style can use braced `\input` to read adjacent `.tex`, `.def`, `.cfg` and `.sty` files from its own bundle. Standalone commands keep downloaded entries in memory for one invocation. VS Code can also reuse verified downloads across commands in the same editor session. Use a project-local style and its dependencies when a document needs to build offline.

The catalogue identifies available files. Actual rendering depends on the compiler’s support for the commands they use. A style declaring a minimum LaTeX2e format date can request up to 2025-11-01, the kernel date in this snapshot. A missing required package, a failed verification or an unsupported command produces a diagnostic and preserves the previous PDF. Errors in downloaded code identify the package file and line and point the editor to the requesting declaration. Bare package names are eligible for download. Explicit paths such as `parts/survey-math` resolve within the project.

### Built-in packages

| Native package | Supported usage |
| --- | --- |
| `fontawesome5` | Load solid, regular and brand glyphs from the package when a document uses them. [Package icons](#package-icons) |
| `geometry` | Use `\geometry{a5paper,landscape,hmargin={15mm,19mm},vmargin=13mm}` in the preamble. Package options accept the same keys. |
| `xcolor` and `color` | Define colors with `\definecolor` using HTML, RGB (0–255), rgb (0–1), gray or cmyk. Name a mix with `\colorlet{tide}{blue!75!black}`. Apply it with `\textcolor{tide}{...}` or `{\color{tide}...}`. |
| `url` | `\url{...}` sets a literal URL in monospace. Percent escapes, underscores and fragments are preserved, and long addresses can wrap at punctuation. |
| `hyperref` | `\href` and `\url` create external links. Use `\nolinkurl` for an unlinked address. Set `colorlinks`, `urlcolor`, `hidelinks`, `pdftitle` and `pdfauthor` as package options or with `\hypersetup`. |
| `graphicx` | `\graphicspath{{images/}{figures/}}` adds project-relative image directories in search order. `\includegraphics[width=60pt,height=18pt,keepaspectratio]{signal}` fits the image within both bounds. |
| `booktabs` | Use `\toprule`, `\midrule`, `\bottomrule` or `\addlinespace` in block `tabular` environments. `\cmidrule(lr){2-3}` draws a trimmed rule across columns 2 and 3. Adjacent rules share a baseline. |
| `amsmath` | `\DeclareMathOperator{\rank}{rank}` declares an upright operator. Use `\operatorname{dim}` inline or `\text{for both stations}` for words and spaces within a formula. |

Input files must resolve inside the project directory. The main document can contain up to 16 MiB. Per build, the compiler permits up to 4 MiB of included text, 4,095 file inclusions and 64 active source files including the main document. Nest chapters with `\input` inside `\include`.

For an image, load `graphicx` and put `\includegraphics[width=0.5\linewidth]{parts/signal.png}` in its own paragraph. A static PNG can use grayscale, RGB, a palette or an alpha channel. Samples are normalized to eight bits per component. Each file and its decoded pixels must fit within 32 MiB each, with a 64 MiB image budget per build. PNGs charge the size of their stored color and alpha streams after compression. Widths, heights and path resolution also work inside centered blocks. A document can ship its images alongside its sources.

Use `\includegraphics{parts/channel-key.jpg}` for a JPEG. Explicit `.jpg` and `.jpeg` extensions are case-insensitive. For an extensionless name the compiler tries `.png`, `.jpg`, `.jpeg`, `.pdf`, `.svg` and `.eps` in that order. For each extension it searches the document directory and then the directories in `\graphicspath`. The CLI validates 8-bit sequential and progressive DCT images in grayscale, RGB and CMYK, and embeds the original compressed stream once per resolved path. JFIF density sets the natural width and height, with a 72 dpi fallback. The 64 MiB build budget charges the larger of a JPEG's compressed and decoded sizes.

Use `\includegraphics[width=45mm]{parts/inlet.svg}` for static SVG artwork. The compiler supports paths (including curves and arcs), rectangles, circles, ellipses, lines, polylines, polygons, groups, transforms and local `<use>` references. Solid fills and strokes accept inline style declarations and per-paint opacity. Plain, left-anchored ASCII text can use the standard serif, sans-serif and monospace fonts. `viewBox` and `preserveAspectRatio` control the fit. CSS pixels are 1/96 inch. Stylesheets, gradients, masks, filters, embedded images and external resources are outside this subset. [SVG example](../tests/fixtures/documents/parts/inlet.svg)

Use `\includegraphics[page=2,width=64mm]{parts/pier-cards.pdf}` to select a PDF page. Numbering starts at one and defaults to the first page. The compiler clips the artwork to the intersection of the crop and media boxes, applies the page's rotation and physical units, then applies the requested `graphicx` transforms. Fonts and graphics remain PDF resources, so selectable source text stays selectable. Repeated placements of the same file and page share an object. Page annotations, form controls and document actions are omitted. Password-protected inputs and uncommon encodings in multi-stream page contents are outside the supported subset. [PDF page example](../tests/fixtures/documents/piers.tex)

Explicit SVG and PDF extensions are case-insensitive. Both formats use the project image search paths and the existing file and build budgets. An invalid image or out-of-range page produces a source diagnostic and preserves the previous PDF.

Binary EPS files can supply an embedded, uncompressed, 8-bit TIFF preview. The compiler uses the EPS bounding box for the natural dimensions and embeds the preview pixels in the PDF. Preview resolution sets the available detail. An EPS file containing only PostScript produces a diagnostic.

### Package icons

Declare `fontawesome5` in the source or load it through another package with `\RequirePackage`. The first icon used in a `build` or `check` loads the official Font Awesome 5 Free 5.15.4 mapping and the font face it needs. The mapping supplies the icon names and commands. The PDF embeds subsets of the used faces and opens offline. [CTAN package and font license](https://ctan.org/pkg/fontawesome5)

~~~tex
\usepackage{fontawesome5}
% In the document body:
\faLinkedinIn{} \faIcon{github} \faIcon[regular]{envelope}
~~~

The package supplies solid, regular and brand icons. A star selects the alternate glyph where the package defines one, for example `\faMapMarker*`. An unused package declaration makes no network request. A project-local `fontawesome5.sty` takes precedence under the usual package lookup rules.

Each invocation keeps the verified mapping and font bytes in memory for its own layout passes. In VS Code, a later build can read those same pinned bytes from the editor session’s temporary cache. If a download is unavailable, both commands finish processing the document with a `?` in place of each affected icon. A warning appears on standard error and in the VS Code output log. Surrounding text and hyperlinks are preserved. Build again with a connection to restore the icons.

Downloaded bytes must match the pinned size and SHA-256 digest. An integrity failure or an unknown name in a successfully downloaded mapping still produces a source error and preserves the last successful PDF.

The icon loader downloads individual Font Awesome resources. Other downloadable styles use the [package catalogue](#downloaded-packages).

### Changing the layout between pages

At document level, `\newgeometry{left=36mm,right=12mm,top=25mm,bottom=22mm}` finishes the current page and applies the margins to the next one. Each call starts with the package's default body size of 70% of the paper width and height. Supply all four margins to set the entire text area explicitly. Paper size and orientation come from the preamble. A `twoside` document using `geometry` mirrors the horizontal margins on even pages.

Use `\savegeometry{plate}` to remember the current layout without interrupting the page. `\loadgeometry{plate}` and `\restoregeometry` start the next page with the saved and preamble layouts respectively. Consecutive switches before any content use the last selected layout.

### Rotating text, tables and images

The order of `graphicx` options matters. In `\includegraphics[width=90pt,angle=90]{signal}` the unrotated image gets the specified width. In `\includegraphics[angle=90,width=90pt]{signal}` the width applies to the rotated box. Positive angles turn counterclockwise. Use `totalheight` to size the entire box when rotation puts part or all of the image below the text baseline.

`\rotatebox[origin=c]{-30}{\includegraphics{signal}}` turns an image 30 degrees clockwise about its center. The default pivot is the left end of the baseline. `origin` accepts center, edge and corner positions, including `lt` (top left), `rb` (bottom right) and `lB` (left baseline). The compiler reuses each image resource, including any PNG transparency mask. [Image rotation example](../tests/fixtures/documents/plates.tex)

`\rotatebox[origin=c]{25}{\textbf{inbound}}` places an unbreakable box in a line. The surrounding text uses its rotated width, height and depth. To turn an entire table, enclose `\begin{tabular}…\end{tabular}` in the last argument. Individual cells can also contain rotated labels. The compiler measures resolved text and cells before rotation, preserves selectable glyphs and vector rules, and moves link hit areas with their labels. [Text and table example](../tests/fixtures/documents/signals.tex)

## Equations and citations

Load `amsmath` to use `align`, `align*` or a nested `aligned` environment. Put `&` before each alignment point and `\\` between rows. Each numbered row can have a `\label`. Cite its number in parentheses with `\eqref`, including before the equation appears. Use `\notag` or `\nonumber` to skip a row number. The `cases` environment lays out two left-aligned columns under one left brace. Use `&` between the expression and its condition, and `\\` between rows. For a single display, use `equation` or `equation*`.

```tex
\begin{align}
  q &= \frac{A}{B} \label{eq:ratio}\\
  z &= \sqrt{\frac{C}{D} + q^2} \label{eq:root}
\end{align}
```

Fractions (`\frac`, `\dfrac` and `\tfrac`) and square roots (`\sqrt`) can nest in inline or display math. A root index can be a number or an expression, as in `\sqrt[n+1]{x}`. A base can carry both a superscript and a subscript.

Use `matrix` for a plain grid, `smallmatrix` for compact inline cells, `pmatrix` for parentheses, `bmatrix` or `Bmatrix` for brackets or braces, and `vmatrix` or `Vmatrix` for single or double bars. Separate columns with `&` and rows with `\\`. Cells accept nested matrices, roots, fractions and scripts.

Place `\bibliography{parts/sources}` where the reference list belongs. It reads `parts/sources.bib` relative to the main source. Separate multiple databases with commas. Use `\cite{zhou,avery}` for a numeric citation, `\cite[p. 4]{avery}` for a note, or `\nocite{*}` to list every entry. The default `\bibliographystyle{plain}` sorts by author or editor, year and title. Choose `unsrt` for citation order. One CLI invocation resolves the numbers and builds the bibliography. `\usepackage{natbib}` with `\bibliographystyle{apalike}` supports parenthetical author–year citations through `\citep`. Equal labels receive suffixes in bibliography sort order. This native subset uses the built-in entry formatter. It supports common TeX accents in bibliography text. BibLaTeX resource processing and Biber are unsupported.

The native formatter handles common entries including `@book`, `@article` and `@inproceedings`. Field values can use nested braces, quoted strings, numbers, month abbreviations and `@string` concatenation with `#`. Select a project-local style with `\bibliographystyle{parts/field-order}`. The [example style](../tests/fixtures/documents/parts/field-order.bst) reads fields, sets `sort.key$` and writes a `thebibliography` with custom `\bibitem[label]{key}` labels. The reader accepts `ENTRY`, `INTEGERS`, `STRINGS`, `MACRO`, `FUNCTION`, `READ`, `EXECUTE`, `ITERATE`, `REVERSE` and `SORT`. Styles can use conditionals, loops, type dispatch, string operations, ASCII name formatting and per-entry variables. The compiler typesets the generated entries in memory.

The style interpreter limits nesting, instructions and string processing per build. A style must emit supported LaTeX inside one `thebibliography` environment. Plain-text labels work. TeX accents in name and width calculations, database preambles, `crossref` inheritance, BibLaTeX and Biber remain gaps. An undefined citation or malformed database fails the build and preserves the previous PDF.

## How to interpret the comparisons

The [document checks](../benchmarks/documents.py) build the same sixteen sources with Rahul TeX, pdfLaTeX and Tectonic. They check the expected body text in page order, reference and citation values, equation alignment, fraction placement, matrix geometry and root-index positions, page count, slide dimensions, the CV's external link, the raster image and transparency mask, and the package example's paper size, title, URL target, text colors and scaled image size. For the signal plates they also measure the page margins, footer positions and colored panels in the rendered rotations. The pier cards check selectable page labels, cropping, orientation and rendered stripe dimensions. The signal card checks the angled label, rotated cell positions and byte-identical JPEG extraction at both scales. Rust integration tests also compile every source as both file types and compare the resulting PDFs byte for byte. Margins, fonts, whitespace and class styling can differ across engines.

The broader compatibility targets have different foundations. pdfLaTeX runs the LaTeX format on pdfTeX with the classes, fonts and packages installed in a TeX distribution. Tectonic uses a XeTeX-derived engine, a versioned resource bundle, native Unicode/OpenType support and automatic TeX and BibTeX reruns. A package can implement its own language using TeX macros and primitives. Full package compatibility requires those execution semantics as well as the commands visible in a document.

Remaining limits include arbitrary TeX primitives and package execution, script-specific paragraph layout, advanced mathematics, general top and bottom float placement, and full BibTeX style semantics. The CLI runs with shell escape disabled. The [benchmark guide](../benchmarks/README.md) describes the measured workloads and reference tool versions.

## Additional reference checks

These probes used pdfTeX 1.40.29 with TeX Live 2026 and Tectonic 0.17.0 with its cached bundle. A successful citation probe required the reference number and bibliography text to appear in the extracted PDF.

| Source feature | Rahul TeX | pdfLaTeX | Tectonic |
| --- | --- | --- | --- |
| Local `.sty` defining an ordinary `\newcommand` | Passed | Passed | Passed |
| `amsmath` aligned equations containing a fraction and a square root | Passed with native equation layout | Passed | Passed |
| A `.bib` database with the `plain` bibliography style | Passed with native bibliography processing | Passed with BibTeX and reruns | Passed with automatic processing |
| `fontspec` selecting a Latin Modern OpenType file and printing accented text | Passed with a static OpenType face | Engine rejected `fontspec` | Passed |

## Explicit spacing

Inside a paragraph, `\vspace` adds space below the line containing the command. In vertical mode it adds space between blocks. At a page opening the starred form preserves the skip. The named skips `\smallskip`, `\medskip` and `\bigskip` have natural sizes of 3, 6 and 12 TeX points. A forced break can specify an extra distance, for example `\\[6pt]` or `\\[-2pt]`. This also works between table, aligned-equation and matrix rows. Table settings such as `\renewcommand{\arraystretch}{1.2}` and `\setlength{\extrarowheight}{3pt}` work in the preamble or before a table. Table rows reserve a minimum depth, so a deep cell can already provide the requested clearance.

The [layout test guide](../tests/README.md#pdf-layout-tests) describes how to verify the positions in the resulting PDF.
