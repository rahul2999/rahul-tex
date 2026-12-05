# Rahul TeX design

Rahul TeX builds existing LaTeX projects locally. The terminal, VS Code, and GitHub Actions use the same Rust CLI. A contributor can build a document from a plain folder or Git checkout without creating a Rahul TeX project.

## First release

### Build and diagnose

- `rahul-tex build <source>` accepts saved UTF-8 `.tex` and `.rv` files. Both contain ordinary LaTeX and use the same compiler. Use `.tex` in shared project examples and keep `.rv` available as an optional alias.
- Use the pinned Tectonic engine with shell escape disabled. Resolve relative inputs and images from the main file's directory, even when the CLI starts elsewhere. Report downloads when the package cache is missing resources. Offer `--offline` to use only local resources and explain how to prepare the cache before going offline.
- Write `<stem>.pdf` beside the source by default. Accept `--output-dir` for CI and other workflows that keep outputs separate. Build into a temporary directory on the destination filesystem and replace the PDF only after success. A failed build exits nonzero and leaves the previous PDF intact.
- Show the build error first and a suggested action when the cause is known. Distinguish an unavailable compiler, a missing project file or font, a package download or offline cache failure, a LaTeX error, and an output write failure. Include the file and line when the compiler supplies them. Make the compiler log available for troubleshooting.
- Offer `rahul-tex doctor` to check compiler discovery, report the CLI and engine versions, and show the package cache location. Keep this check local and free of network requests.
- With `--json`, emit one documented result on standard output with success or failure, the PDF path on success, and diagnostics with a category, message, and available file, line, and suggested action. Send progress and compiler logs to standard error. Document the result format and exit codes for editor and CI integrations.

### Import an Overleaf source ZIP

- Use `rahul-tex import <archive.zip> --into <new-directory>` to extract a source ZIP locally. Preserve relative paths for chapters, images, bibliography files, and custom classes or styles. The extracted folder remains usable with other LaTeX tools.
- Reject unsafe paths, symlinks, conflicting file names, and archives that exceed documented size or entry limits. Stage extraction and publish it only on success. Require a new destination, and leave existing files untouched.
- Show likely root documents after extraction. When several are plausible, list them so the user can choose which source to pass to `build`. Import leaves compilation to an explicit build command.
- Walk users through download, import, build, and manual ZIP upload when sharing changes back. Document how to identify the compiler and TeX Live version selected in Overleaf and explain that import does not carry those settings over. Point users to engine and template compatibility notes when a project needs a different toolchain.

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
| Compiler compatibility | Add an explicit `latexmk` backend for projects that need an installed pdfLaTeX, LuaLaTeX, or Biber workflow. Report the selected engine and version. Publish a tested template and engine matrix and add engine-specific diagnostics. |
| Source ZIP export | Package source files and assets for Overleaf upload or sharing. Preview the file list and exclude credentials, Git metadata, and generated output by default. |
| More distribution and editor integrations | Add a tested extension listing and package-manager installs, then document additional editor and remote environments as they are verified. |

## Implementation order

1. Build the CLI and test the file, error, cache, and PDF replacement behavior.
2. Add ZIP import, the GitHub Actions example, and the shared multi-file fixture.
3. Connect the VS Code preview and verify the first-release workflow on the supported platforms.
