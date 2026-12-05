# Contributing to Rahul TeX

Report ordinary problems in [GitHub Issues](https://github.com/rahul2999/rahul-tex/issues). Include the output of `rahul-tex --version`, your operating system, a small synthetic source, the command you ran, and the expected and observed results. For a spacing issue, identify the element, page and expected distance or alignment. For an editor issue, include your VS Code and extension versions. Report vulnerabilities through the [security policy](SECURITY.md).

## Develop and verify a change

1. Start a feature branch from the latest `main`. Build the project with the [pinned Rust toolchain](README.md#build-and-run).
2. Add a regression test for the behavior you change. Compiler integration tests exercise both input extensions through the CLI. Use synthetic fixtures that can be published with the repository. [Test guide](tests/README.md)
3. Run the compiler checks from the repository root.

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked --offline -- -D warnings
cargo test --locked --offline
```

For extension changes, run `npm test --prefix editors/vscode`. For benchmark changes, run `python3 -m unittest discover -s benchmarks` and validate a timed build. For release tooling, run `python3 -m unittest discover -s tools/release` with Python 3.12. The [benchmark guide](benchmarks/README.md) and [release guide](docs/releases.md) cover full verification.

## Submit a pull request

Target `main` and use a short title that can serve as the squash commit message. Describe what changed, how you verified it, and any remaining limitations. Update the relevant user guide and changelog for user-visible changes. For performance claims, include the input, compiler revision, machine, tool versions and raw samples.

Maintainers squash-merge reviewed changes after checks pass. GitHub deletes the merged feature branch. AI coding agents should also follow the [repository instructions](AGENTS.md).
