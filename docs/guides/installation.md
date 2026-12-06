# Install Rahul TeX

Install the standalone command-line compiler from source on macOS, Linux or Windows. You need Git, rustup and a platform linker for the initial build. On Linux, install pkg-config and the OpenSSL development headers before building (on Debian or Ubuntu, the packages are `pkg-config` and `libssl-dev`). The CLI uses the platform TLS libraries to fetch package styles and optional icon resources on demand. Documents using only local or built-in styles can build offline. An unavailable icon gets a question-mark placeholder. [Downloaded packages](../compatibility.md#downloaded-packages)
{ .intro }

## Get the source

```sh
git clone https://github.com/rahul2999/rahul-tex.git
cd rahul-tex
```

If you already have a checkout, open a terminal in the directory containing `Cargo.toml`.

## Install the compiler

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
