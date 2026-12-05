# Rahul TeX design

The Rust CLI owns the build. The VS Code extension calls that executable and displays its output. A user can build an existing document by passing its path, without creating a project.

## CLI

- `rahul-tex build <source>` accepts a saved UTF-8 `.tex` or `.rv` file. The two extensions use the same LaTeX syntax and compiler.
- Use Tectonic as the local engine with shell escape disabled. Resolve relative inputs and images from the main file's directory, even when the CLI is launched elsewhere. Report package downloads when the local cache is missing dependencies.
- Write the result beside the source as `<stem>.pdf`. Build into a temporary output directory on the same filesystem and replace the PDF only after success. If compilation fails, exit with a nonzero status and preserve the previous PDF.
- Keep the terminal output readable. Provide a `--json` mode for the extension with a single result on standard output, including the PDF path on success and file and line information for diagnostics when available. Send progress and compiler logs to standard error.

## VS Code extension

- Add **Rahul TeX: Build and Preview** for saved `.tex` and `.rv` files. If the file has unsaved edits, save it before invoking the CLI or stop if the save is canceled.
- Find the CLI on the extension host's PATH or accept a user-configured executable path. Start the process with an argument list so paths with spaces work. Run builds only in trusted workspaces and report a missing CLI with installation guidance.
- Open the generated PDF in a side-by-side preview and refresh it on a successful build. On failure, show compiler diagnostics and keep the last successful preview visible with a stale indicator.
- Start with manual builds. Build on save can follow once the manual workflow is reliable.

## Implementation order

1. Build and test the CLI against representative `.tex` and `.rv` files.
2. Add the VS Code extension using the CLI's build and diagnostic interface.
3. Package the CLI for tested platforms and the extension as a VSIX. See the [release guide](releases.md).
