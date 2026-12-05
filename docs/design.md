# Rahul TeX design

Rahul TeX builds existing LaTeX projects locally. The terminal, VS Code, and GitHub Actions use the same Rust CLI. A contributor can build a document from a plain folder or Git checkout without creating a Rahul TeX project.

## First release

### Standalone compiler

Implement the LaTeX-to-PDF pipeline in Rust within Rahul TeX. Own source parsing, command and macro handling, layout, pagination, and diagnostics. Use libraries for focused tasks such as font handling, image decoding, and writing PDF objects. The CLI ships the resources needed by its supported subset and compiles offline without installing or invoking another TeX tool.

Start with a documented subset of ordinary LaTeX. The first build milestone is a readable PDF from the example document, including its section, inline formatting, and displayed equation. Extend coverage through representative fixtures for multi-file documents, images, and basic citations. Publish the supported commands and environments. Report unsupported constructs at their source location and fail the build so an incomplete PDF does not replace the previous result.

### Build and diagnose

- `rahul-tex build <source>` accepts saved UTF-8 `.tex` and `.rv` files. Both contain ordinary LaTeX and use the same compiler. Use `.tex` in shared project examples and keep `.rv` available as an optional alias.
- Resolve relative inputs and images from the main file's directory, even when the CLI starts elsewhere. Keep shell escape disabled and require no network access to build supported documents.
- Write `<stem>.pdf` beside the source by default. Accept `--output-dir` for CI and other workflows that keep outputs separate. Build into a temporary directory on the destination filesystem and replace the PDF only after success. A failed build exits nonzero and leaves the previous PDF intact.
- Show the build error first and a suggested action when the cause is known. Distinguish unsupported commands or packages, missing project files or fonts, malformed LaTeX, and output write failures. Include the file and line when the compiler supplies them. Make the compiler log available for troubleshooting.
- Offer `rahul-tex doctor` to report the CLI version, the supported LaTeX features, and the availability of required bundled resources. Keep this check local and free of network requests.
- With `--json`, emit one documented result on standard output with success or failure, the PDF path on success, and diagnostics with a category, message, and available file, line, and suggested action. Send progress and compiler logs to standard error. Document the result format and exit codes for editor and CI integrations.

### Import an Overleaf source ZIP

- Use `rahul-tex import <archive.zip> --into <new-directory>` to extract a source ZIP locally. Preserve relative paths for chapters, images, bibliography files, and custom classes or styles. The extracted folder remains usable with other LaTeX tools.
- Reject unsafe paths, symlinks, conflicting file names, and archives that exceed documented size or entry limits. Stage extraction and publish it only on success. Require a new destination, and leave existing files untouched.
- Show likely root documents after extraction. When several are plausible, list them so the user can choose which source to pass to `build`. Import leaves compilation to an explicit build command.
- Walk users through download, import, build, and manual ZIP upload when sharing changes back. Explain that import preserves source files and assets. Building an imported project depends on the commands and packages it uses. Document representative supported projects and how to interpret an unsupported-feature diagnostic.

### Preview in VS Code

- **Rahul TeX: Build and Preview** calls the CLI with an argument list and shows a side-by-side PDF preview. Save edits first and stop if the user cancels. Let users choose the main file when working from a chapter.
- Discover the CLI on the extension host's PATH or use a user-configured executable. Explain missing or incompatible CLI installations. Run builds only in trusted workspaces.
- Refresh the preview after a successful build. Display CLI diagnostics in Problems and mark the previous preview as stale when a build fails. Start with manual builds.

### Work with GitHub

- Document a clone, edit, build, commit, pull, and push workflow using ordinary Git and VS Code Source Control. Reuse the user's configured Git authentication. Keep source files and assets in Git, and ignore generated PDFs and auxiliary files by default.
- Ship a copyable GitHub Actions example that installs a pinned Rahul TeX release, checks its checksum, and runs the same build command against the main file on pushes and pull requests. Upload the PDF as a workflow artifact. The example uses read-only repository access and needs no project secrets.
- Use pull requests for coauthoring and review. First-release GitHub integration covers a local checkout and CI builds. See the follow-up below for in-editor GitHub project setup and sync.

### Release checks

- Test the CLI and packaged downloads on macOS arm64 and x64, Linux x64, and Windows x64. Verify the VSIX with desktop VS Code on macOS, Linux, and Windows. List the tested combinations in the release notes.
- Before shipping, import a representative Overleaf ZIP with included chapters, an image, and a bibliography. Build from the terminal, preview in VS Code, and build the same project in release CI using the packaged executable. Introduce an error in an included chapter and verify the terminal and VS Code report the same location, the previous PDF survives, and the workflow reports failure.
- Ship checksummed CLI downloads and a VSIX through the [tag-driven release process](releases.md). Include a quick start, installation troubleshooting, and a compatibility table. See the [test plan](../tests/README.md) for the checks.

## Follow-up releases

| Feature | Scope |
| --- | --- |
| GitHub project setup and sync | Open a GitHub repository by URL, connect an existing local project to a remote, and show branch and ahead/behind status in VS Code. Offer explicit pull and push through the existing Git integration. Preview changes, surface conflicts in the diff editor, and preserve local edits. Repository creation or publishing requires an explicit user action. |
| Build on save and CLI watch | Rebuild when the main file, included chapters, bibliography, or assets change. Debounce saves, avoid overlapping builds for the same target, and keep the last good preview. |
| Source and PDF navigation | Add SyncTeX so users can jump from source to PDF and back. Verify navigation from included chapters as well as the main file. |
| Compiler compatibility | Expand Rahul TeX's support for LaTeX commands, packages, math, and bibliography features. Add fixtures for specific documents and update the compatibility guide as each feature lands. |
| Source ZIP export | Package source files and assets for Overleaf upload or sharing. Preview the file list and exclude credentials, Git metadata, and generated output by default. |
| More distribution and editor integrations | Add a tested extension listing and package-manager installs, then document additional editor and remote environments as they are verified. |

## Implementation order

1. Build the Rust compiler and CLI. Compile the example as both `.tex` and `.rv`, test unsupported-feature diagnostics, and verify that failed builds preserve the existing PDF.
2. Add ZIP import, the GitHub Actions example, and the shared multi-file fixture.
3. Connect the VS Code preview and verify the first-release workflow on the supported platforms.
