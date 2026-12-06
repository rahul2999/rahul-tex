# Install Rahul TeX

Install the standalone command-line compiler from source on macOS, Linux or Windows. You need Git, rustup and a platform linker for the initial build. On Linux, install pkg-config and the OpenSSL development headers before building (on Debian or Ubuntu, the packages are `pkg-config` and `libssl-dev`). The CLI uses the platform TLS libraries to download optional icon resources on first use. With no network connection, the compiler substitutes a question mark for each affected icon and can still produce the PDF. [Package icon settings](../compatibility.md#package-icons)
{ .intro }

## Get the source

```sh
git clone https://github.com/rahul2999/rahul-tex.git
cd rahul-tex
```

If you already have a checkout, open a terminal in the directory containing `Cargo.toml`.

## Install the compiler

Install the Rust toolchain pinned by the checkout, then ask Cargo to install the release executable. The repository includes its Rust dependencies.

```sh
rustup show active-toolchain
cargo install --path . --locked --offline
```

The first command runs rustup's toolchain selection in the checkout. It downloads the pinned toolchain and components if they are missing. The Cargo command then uses the vendored crates. You can close the repository once installation finishes.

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
    cargo build --release --locked --offline
    ./target/release/rahul-tex build examples/hello.tex
    ```

=== "Windows PowerShell"

    ```powershell
    cargo build --release --locked --offline
    .\target\release\rahul-tex.exe build examples\hello.tex
    ```

Open the resulting PDF at `examples/hello.pdf`. [Build your first PDF](first-pdf.md) or [configure the VS Code extension](../../editors/vscode/README.md).
