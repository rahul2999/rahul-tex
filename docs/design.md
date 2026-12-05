# First-release design

Rahul TeX will be a document-based macOS app. A user can open an existing LaTeX source file, edit it, and compile it to PDF without creating a separate project.

## Editor and files

Use Swift and AppKit for the editor and PDFKit for the preview. The editor accepts `.tex` and `.rv` as UTF-8 LaTeX source. New documents default to `.rv`. Saving a document keeps its extension, and **Save As** offers both extensions. Files should open from Finder as well as from the app.

## Compilation

Run the bundled Tectonic engine in a separate process and use the source directory to resolve relative inputs and images. Run with shell escape disabled. Show package downloads and build progress in the UI. After a successful build, write the PDF beside the source and refresh the preview. On failure, show the first actionable diagnostic, link it to the source when a file and line are available, and retain the previous PDF.

## Releases

Start with `v0.1.0` and provide downloads for Apple Silicon and Intel Macs. After build and compile checks are in place, tag a verified commit from `main`. The planned GitHub Actions workflow will build the downloads and checksums, then prepare a draft release for review.
