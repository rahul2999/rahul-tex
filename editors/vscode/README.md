# Rahul TeX for VS Code

Edit `.tex` and `.rv` files, check them locally, and open the compiled PDF beside the source. Both extensions use VS Code’s LaTeX highlighting, bracket matching and commenting commands.

## Install and build

1. Use desktop VS Code 1.149 or later with the built-in LaTeX and PDF Preview extensions enabled.
2. Install the Rahul TeX CLI with support for `check --json` on the extension host. Add it to PATH, or set **Rahul Tex: Executable Path** in your user settings to the absolute path to the executable. In a source checkout, `cargo build --release --locked --offline` creates `target/release/rahul-tex` (`rahul-tex.exe` on Windows).
3. Choose **Extensions: Install from VSIX…** and select the Rahul TeX VSIX. Open a trusted folder and a saved source file.
4. Run **Rahul TeX: Build and Preview** from the editor title bar or Command Palette. It saves your source, builds a sibling PDF, and opens the actual PDF in VS Code’s viewer. Run the command again to refresh it. A failed build leaves the last successful PDF available and reports the error in Problems.

After a build or check, the extension remembers which open project read each chapter. For a chapter shared by several documents, or to select a main file before the first build, run **Rahul TeX: Select Main Document** once in the workspace folder. This sets `rahulTex.mainFile` to a folder-relative path. Clear that setting to build independent documents directly. The compiler searches beside the main document first, then under the workspace folder.

## Linting

After a 180 ms typing pause, the extension checks braces and environment pairs in the edited file. It skips comments, escaped characters, inline verbatim text and literal listing bodies. File-local checks are limited to 256 Ki UTF-16 code units and 50 warnings per document. Intentionally split constructs can be checked with the compiler alone.

On save, Rahul TeX checks the main document, including the inputs it reads, and reports the compiler’s diagnostic at its source location. **Rahul TeX: Check Document** runs this check manually. Checking parses and paginates saved inputs without writing a PDF. Build and Preview also reports output errors. When additional TeX inputs have unsaved edits, the manual commands ask before saving them.

Set `rahulTex.lintOnType` or `rahulTex.checkOnSave` to `false` to disable either check. Syntax highlighting and live structural checks also work in Restricted Mode. Compiler commands require a trusted workspace.

The extension has no runtime npm dependencies. It uses the Rahul TeX CLI installed on the extension host and the PDF viewer shipped with VS Code.

## Build the VSIX from source

Use Node.js 24 and npm. From the repository root, install the locked release tools, run the extension tests and package the VSIX. These commands use the same packager as the release workflow.

```sh
npm ci --prefix tools/release --ignore-scripts --no-audit --no-fund
npm test --prefix editors/vscode
mkdir -p target/vscode
cd editors/vscode
../../tools/release/node_modules/.bin/vsce package --no-dependencies --out ../../target/vscode/rahul-tex.vsix
```

In PowerShell, create the output directory with `New-Item -Force -ItemType Directory target/vscode` and invoke `../../tools/release/node_modules/.bin/vsce.cmd` from `editors/vscode`. In the Command Palette, choose **Extensions: Install from VSIX…** and select the generated file.
