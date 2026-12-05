# Test plan

## CLI

| Scenario | Expected result |
| --- | --- |
| Build the [example](../examples/hello.rv) and the same source saved as `hello.tex` | Both commands succeed and write a readable PDF beside their respective source files. |
| Build from another directory using a path with spaces | The CLI handles the path correctly and resolves relative inputs and images from the source file's directory. |
| Build a file with a LaTeX error after a successful build | The CLI exits nonzero, reports the error location when available, and leaves the previous PDF unchanged. |
| Build with `--json` | Standard output contains a single machine-readable result. Progress and compiler logs go to standard error. |

## VS Code extension

| Scenario | Expected result |
| --- | --- |
| Run **Rahul TeX: Build and Preview** on a saved `.tex` or `.rv` source | The extension runs the CLI and opens or refreshes the PDF preview. |
| Build with unsaved edits | The file is saved before the build or the action stops when the user cancels the save. |
| Build after introducing a LaTeX error | The extension displays the diagnostic and marks the previous preview as stale. |
| Invoke the command without the CLI installed or in a restricted workspace | The extension explains why a build cannot start. |

Test release binaries on clean environments for each supported platform. Keep routine tests independent of package downloads where practical.
