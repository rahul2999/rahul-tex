# Contributing to Rahul TeX

Report ordinary problems in [GitHub Issues](https://github.com/rahul2999/rahul-tex/issues). Include the output of `rahul-tex --version`, your operating system, a small synthetic source, the command you ran, and the expected and observed results. For a spacing issue, identify the element, page and expected distance or alignment. For an editor issue, include your VS Code and extension versions. Report vulnerabilities through the [security policy](SECURITY.md).

## Develop and verify a change

1. Start a feature branch from the latest `main`. Build the project with the [pinned Rust toolchain](README.md#build-and-run).
2. Add a regression test for the behavior you change. Compiler integration tests exercise both input extensions through the CLI. Use synthetic fixtures that can be published with the repository. [Test guide](tests/README.md)
3. Run the compiler checks from the repository root.

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

For extension changes, run `npm test --prefix editors/vscode`. For benchmark changes, run `python3 -m unittest discover -s benchmarks` and validate a timed build. For release tooling, run `python3 -m unittest discover -s tools/release` with Python 3.12. The [benchmark guide](benchmarks/README.md) and [release guide](docs/releases.md) cover full verification.

## Preview the documentation

Use Python 3.12 from the repository root. On macOS or Linux, run these commands.

```sh
python3 -m venv .venv-docs
. .venv-docs/bin/activate
python -m pip install -r tools/docs/requirements.txt
python -m mkdocs serve
```

On Windows, use `py -3.12 -m venv .venv-docs` and activate the environment with `.\.venv-docs\Scripts\Activate.ps1` in PowerShell. Open the local URL printed by MkDocs. Run `python -m mkdocs build --strict` followed by `python -m unittest discover -s tools/docs` to validate the generated site and example downloads in `site/`, as CI does.

Edit documentation under `docs/` and navigation in `mkdocs.yml`. The editor, benchmark and contributor guides are published from their existing repository files. The first-PDF guide includes the checked-in example. When updating dependencies, edit `tools/docs/requirements.in`, regenerate the lock with the following command, then test a clean installation.

```sh
uv pip compile --upgrade --python-version 3.12 --universal --no-header --no-annotate tools/docs/requirements.in -o tools/docs/requirements.txt
```

In the repository's **Settings → Pages**, select **GitHub Actions** as the build source before the first deployment. Pull requests build the site in strict mode. A successful build on main publishes it. To redeploy, run **Actions → Documentation → Run workflow** on main.

## Submit a pull request

Target `main` and use a short title that can serve as the squash commit message. Describe what changed, how you verified it, and any remaining limitations. Update the relevant user guide and changelog for user-visible changes. For performance claims, include the input, compiler revision, machine, tool versions and raw samples.

When changing released behavior, include a regression test that uses the document, command or editor setting as an existing user would. Keep that case passing with its original expectations. Cover any new opt-in behavior separately. [Backward compatibility policy](docs/compatibility.md#backward-compatibility)

GitHub requires the branch to be up to date with main and all five checks to pass before merging. These are the Ubuntu, macOS and Windows compiler jobs, **Editor, benchmark and release tools**, and **Build documentation**. Maintainers squash-merge reviewed changes. GitHub deletes the merged feature branch. AI coding agents should also follow the [repository instructions](AGENTS.md).
