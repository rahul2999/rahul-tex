# Rahul TeX for VS Code

Edit `.tex` and `.rv` files, check them locally, and open the compiled PDF beside the source. Both extensions use VS Code’s LaTeX highlighting, bracket matching and commenting commands.

The development CLI and extension also check and preview saved `.md` reports. Markdown uses its usual editor highlighting. Run **Rahul TeX: Build and Preview** to open the PDF. [Markdown guide](../../docs/guides/markdown.md)

## Install and build

1. Use desktop VS Code 1.149 or later with the built-in LaTeX and PDF Preview extensions enabled.
2. Install the Rahul TeX CLI with support for `check --json` on the extension host. Add it to PATH, or set **Rahul Tex: Executable Path** in your user settings to the absolute path to the executable. In a source checkout, `cargo build --release --locked` creates `target/release/rahul-tex` (`rahul-tex.exe` on Windows).
3. Get the VSIX for a published version from [GitHub Releases](https://github.com/rahul2999/rahul-tex/releases), or build one from source using the instructions below. Choose **Extensions: Install from VSIX…** and select the Rahul TeX VSIX. Open a trusted folder and a saved source file.
4. Run **Rahul TeX: Build and Preview** from the editor title bar or Command Palette. It saves your source, builds a sibling PDF, and opens the actual PDF in VS Code’s viewer. Run the command again to refresh it, or enable automatic preview updates below. A failed build leaves the last successful PDF available and reports the error in Problems.

After a build or check, the extension remembers which open project read each chapter. For a chapter shared by several documents, or to select a main file before the first build, run **Rahul TeX: Select Main Document** once in the workspace folder. This sets `rahulTex.mainFile` to a folder-relative path. Clear that setting to build independent documents directly. The compiler searches beside the main document first, then under the workspace folder.

## Package registries

Set `rahulTex.registries` in **User Settings (JSON)** to select the CTAN mirrors used by checks, builds and previews. For remote development, configure the setting on the extension host.

```json
{
  "rahulTex.registries": [
    "https://mirrors.ibiblio.org/CTAN",
    "https://ctan.math.illinois.edu"
  ]
}
```

The CLI tries the listed roots in order and uses the first verified copy. An empty array inherits `RAHUL_TEX_REGISTRIES` from the extension host, then the CLI defaults. A nonempty array replaces both. [CLI registry reference](../../docs/reference/cli.md#package-registries)

The first check or build downloads the package files the document needs. Later checks and builds in the same VS Code window reuse those files after verifying their checksums. Editing text still rebuilds the PDF from the current sources. A different registry list uses a separate cache. Failed downloads are retried on the next compilation. The extension removes its temporary package cache when it shuts down normally.

## Refresh a preview on save

Open a PDF with **Rahul TeX: Build and Preview**, then enable **Rahul Tex: Rebuild Preview On Save** in Settings for the workspace. You can also add this to the workspace settings file.

```json
{
  "rahulTex.rebuildPreviewOnSave": true
}
```

Saving the main source or a known included project input rebuilds each open preview that uses it. The extension also tracks graphics and project fonts reported by the CLI, including changes made outside VS Code. Rapid saves are grouped. A manual preview can reuse a running save build for the same revision. The PDF refreshes beside your source and focus stays in the editor. A failed build keeps the last successful PDF and reports the error in Problems. Close a preview to stop rebuilding it on save.

The default is manual preview refresh with compiler checks on save. You can use automatic preview refresh independently of `rahulTex.checkOnSave`.

## Build status and troubleshooting

During a manual build or check, click **Building PDF** or **Checking TeX** in the status bar or run **Rahul TeX: Cancel Compilation** from the Command Palette. After an edit, click **PDF out of date** to rebuild the open preview.

Use **Show Problems** on a failed build to jump to the diagnostics. If VS Code cannot run the compiler, choose **Configure CLI** and set `rahulTex.executablePath` to the executable on the extension host. **Rahul TeX: Show Output** opens the local log with compiler errors and the paths of successful manual builds.

If a project has a `.rahul-tex-version` file, builds and checks use the CLI's version check. On a mismatch, Problems shows the pin and both versions. Choose **Configure CLI** to select a matching executable. Saving a corrected pin rechecks open projects when checks on save or automatic preview builds are enabled.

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
