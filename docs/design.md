# First-release design

Rahul TeX will be a document-based macOS app. A user can open an existing LaTeX source file, edit it, and compile it to PDF without creating a separate project.

## Editor and files

Use Swift and AppKit for the editor and PDFKit for the preview. The editor accepts `.tex` and `.rv` as UTF-8 LaTeX source. New documents default to `.rv`. Saving a document keeps its extension, and **Save As** offers both extensions. Files should open from Finder as well as from the app.

## Compilation

Run the bundled Tectonic engine in a separate process and use the source directory to resolve relative inputs and images. Run with shell escape disabled. Show package downloads and build progress in the UI. After a successful build, write the PDF beside the source and refresh the preview. On failure, show the first actionable diagnostic, link it to the source when a file and line are available, and retain the previous PDF.

## Releases

The first release will provide downloads for Apple Silicon and Intel Macs. A version tag on a verified `main` commit will trigger GitHub Actions to build, test, and attach the downloads to a draft release. See the [release guide](releases.md) for the full workflow.
