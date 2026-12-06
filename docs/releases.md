# Releasing Rahul TeX

Pushing a version tag starts the [release workflow](../.github/workflows/release.yml). It builds the tagged commit, tests the packaged downloads, and attaches them to a draft GitHub Release. Publishing the draft is a separate maintainer action.

## Try the workflow without a tag

Open **Actions → Release → Run workflow** and choose the branch to test. The manual run exercises the same build, packaging, desktop preview tests and checksum checks. Download `release-bundle` from the workflow run to inspect the files. A dry run of a stable CLI version checks the dated changelog and includes those notes in the workflow bundle. A development version can use the Unreleased changelog.

## Prepare and tag a release

For the first published release, use the documented interfaces and passing fixtures at its tag as the compatibility baseline. For each later release, run the retained regression cases for earlier releases and check changes against the [backward compatibility policy](compatibility.md#backward-compatibility). If a previously supported document, script or editor workflow breaks, fix it before tagging. Record user-visible fixes, opt-ins and deprecations in the release notes.

1. In a regular PR, set the CLI version in `Cargo.toml`, update the root package entry in `Cargo.lock`, and add a nonempty dated changelog section such as `## 0.1.0 - 2026-12-05`. The VSIX uses the version in `editors/vscode/package.json`. Bump it when shipping an updated plugin.
2. After merging, choose a verified commit on `main`. The release tag is `v` followed by the exact CLI version. The workflow checks that the tag still resolves to the triggering commit, that the commit is reachable from `origin/main`, and that its changelog has release notes. An older commit on `main` is eligible if it already contains the workflow.
3. Create an annotated tag locally. Set the two variables to the intended version tag and full commit SHA.

```sh
release_commit=REPLACE_WITH_VERIFIED_COMMIT_SHA
release_tag=REPLACE_WITH_RELEASE_TAG
git fetch origin main &&
  git merge-base --is-ancestor "$release_commit" origin/main &&
  git tag -a "$release_tag" "$release_commit" -m "Rahul TeX $release_tag"
```

Review the tag, target commit and verification results before pushing. Push the single approved tag.

```sh
git push origin "refs/tags/$release_tag"
```

## Downloads and checks

| Download | GitHub-hosted build and test platform |
| --- | --- |
| `rahul-tex-<version>-macos-arm64.tar.gz` | Apple Silicon, macOS 15 |
| `rahul-tex-<version>-macos-x64.tar.gz` | Intel, macOS 15 |
| `rahul-tex-<version>-linux-x64.tar.gz` | x64 Linux, built on Ubuntu 22.04 with glibc |
| `rahul-tex-<version>-windows-x64.zip` | Windows x64, MSVC |
| `rahul-tex-<plugin-version>.vsix` | Packaged once and installed for the desktop tests on all four runners |
| `SHA256SUMS` | SHA-256 digests of the five downloads |

Each CLI archive contains the executable, the project license and third-party notices. The native jobs use the pinned Rust toolchain. Cargo downloads the versions recorded in the tagged commit’s `Cargo.lock` from crates.io. Both test and release builds use `--locked`. They run the Rust tests, unpack the archive, verify the executable version, and build both example formats with an empty PATH. The PDFs must be byte-identical. The jobs also install the shared VSIX into an isolated profile and exercise builds, preview and error recovery with the unpacked CLI.

Release-only npm tools are pinned in `tools/release/package-lock.json`. The build jobs have read-only repository access. The draft job receives write access after all four native jobs and asset verification pass. It rechecks the tag, attaches the downloads and checksum file, and compares GitHub’s uploaded asset digests with the local files. The dated changelog section supplies the draft notes.

## Review and publish

Inspect the draft notes, tag target and assets. Download the packages and `SHA256SUMS` into the same directory. On Linux, run `sha256sum -c SHA256SUMS`. On macOS, use `shasum -a 256 -c SHA256SUMS`. On Windows, use `Get-FileHash -Algorithm SHA256` to compare downloads with the listed values. These builds have no Developer ID signature, Apple notarization or Windows publisher signature.

Rerun failed jobs after a transient failure. A rerun can complete the existing draft for the same tag and keeps any edited notes. A published release stops the upload job. For a source correction, merge the fix and prepare a new version tag. Publish the draft only after the listed downloads have been reviewed.
