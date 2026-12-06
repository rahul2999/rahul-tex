# Install Rahul TeX

Use the standalone CLI from a terminal, or install the VS Code extension alongside it for linting and PDF preview.
{ .intro }

## Install from a release

[Rahul TeX v0.1.0](https://github.com/rahul2999/rahul-tex/releases/tag/v0.1.0) is the first stable release. Choose the CLI archive for the machine where you will compile your documents.

| Platform | CLI download |
| --- | --- |
| macOS on Apple Silicon | [rahul-tex-0.1.0-macos-arm64.tar.gz](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/rahul-tex-0.1.0-macos-arm64.tar.gz) |
| macOS on Intel | [rahul-tex-0.1.0-macos-x64.tar.gz](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/rahul-tex-0.1.0-macos-x64.tar.gz) |
| Linux x64 with glibc (built on Ubuntu 22.04) | [rahul-tex-0.1.0-linux-x64.tar.gz](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/rahul-tex-0.1.0-linux-x64.tar.gz) |
| Windows x64 | [rahul-tex-0.1.0-windows-x64.zip](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/rahul-tex-0.1.0-windows-x64.zip) |

1. Download your CLI archive and the [v0.1.0 checksums](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/SHA256SUMS). For the editor integration, also download the [VS Code extension (.vsix)](https://github.com/rahul2999/rahul-tex/releases/download/v0.1.0/rahul-tex-0.1.0.vsix).
2. Compute the SHA-256 digest of each file you downloaded and compare it with the line for that exact filename in `SHA256SUMS`. On macOS, run `shasum -a 256 FILE`. On Linux, run `sha256sum FILE`. In PowerShell, run `Get-FileHash -Algorithm SHA256 FILE`. Replace `FILE` with the downloaded filename. Proceed after the digests match.
3. Extract the archive. Place `rahul-tex` or `rahul-tex.exe` in a directory on PATH, then run `rahul-tex --version`. The CLI archives include third-party notices. The macOS builds are unsigned and unnotarized, and the Windows build is unsigned.
4. For VS Code, run **Extensions: Install from VSIX…** in the Command Palette and choose the downloaded file. If VS Code cannot find the CLI on PATH, set `rahulTex.executablePath` to the extracted executable on the extension host. [Editor setup](../../editors/vscode/README.md)

## Build from source

You need Git, rustup and a platform linker. On Linux, install pkg-config and the OpenSSL development headers (on Debian or Ubuntu, `pkg-config` and `libssl-dev`). The CLI uses platform TLS libraries to fetch missing package styles and optional icons. Documents that use local or built-in styles can build offline. [Downloaded packages](../compatibility.md#downloaded-packages)

### Get the source

```sh
git clone https://github.com/rahul2999/rahul-tex.git
cd rahul-tex
```

If you already have a checkout, open a terminal in the directory containing `Cargo.toml`.

### Install the compiler

Install the Rust toolchain pinned by the checkout, then ask Cargo to install the release executable.

```sh
rustup show active-toolchain
cargo install --path . --locked
```

Rustup downloads any missing toolchain components. Cargo downloads the dependency versions pinned in `Cargo.lock` from crates.io, verifies their checksums, and caches them for future builds. A fresh installation needs an internet connection. Once installed, the CLI can run outside the checkout.

Cargo stores intermediate files for compilation and tests in `target/`. The release CLI is the single executable at `target/release/rahul-tex` (`rahul-tex.exe` on Windows). After building the release executable, `cargo clean --profile dev` frees the local debug and test outputs. Cargo regenerates them the next time you run a debug build or the tests.

## Verify the installation

```sh
rahul-tex --version
rahul-tex --help
```

If the shell cannot find `rahul-tex`, add Cargo's bin directory to PATH. With the default Cargo installation, these commands set it for the current terminal session.

=== "macOS and Linux"

    ```sh
    export PATH="$HOME/.cargo/bin:$PATH"
    command -v rahul-tex
    ```

=== "Windows PowerShell"

    ```powershell
    $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
    Get-Command rahul-tex
    ```

If you configured a custom Cargo installation root, use its `bin` directory.

## Run directly from a checkout

To keep the executable inside the repository, build the release target and call it by path.

=== "macOS and Linux"

    ```sh
    cargo build --release --locked
    ./target/release/rahul-tex build examples/hello.tex
    ```

=== "Windows PowerShell"

    ```powershell
    cargo build --release --locked
    .\target\release\rahul-tex.exe build examples\hello.tex
    ```

Open the resulting PDF at `examples/hello.pdf`. [Build your first PDF](first-pdf.md) or [configure the VS Code extension](../../editors/vscode/README.md).
