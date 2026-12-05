# Releasing Rahul TeX

This guide describes the release workflow to implement once the app can be built and packaged. The first planned version is `v0.1.0`.

## Prepare and tag a release

1. Prepare the app version and a dated changelog entry in a regular PR. Use the changelog as the source for release notes, including the minimum supported macOS version and any installation requirements.
2. After the PR merges, fetch `origin/main`. Pick the full SHA of a commit on `main` with a successful build and test run for that exact SHA. Confirm the app version, changelog and intended tag agree.
3. Create an annotated version tag on that commit. Push only that tag. A version tag push starts the GitHub Actions release workflow.

Example for the first release, with `<verified-sha>` replaced by the commit that passed CI:

```sh
release_commit=REPLACE_WITH_VERIFIED_COMMIT_SHA
git fetch origin main &&
  git merge-base --is-ancestor "$release_commit" origin/main &&
  git tag -a v0.1.0 "$release_commit" -m "Rahul TeX v0.1.0" &&
  git push origin refs/tags/v0.1.0
```

## GitHub Actions

- **CI** builds and tests pull requests and pushes to `main`. Use a consistent check name so it can become a required check in the `main` ruleset after the workflow is running.
- **Validate the release tag** before packaging. Resolve the tag to its commit, confirm the commit is reachable from `origin/main`, and check the version against the app and changelog. Build the tagged commit even if `main` moves during the run.
- **Build and test the downloads** for Apple Silicon and Intel. Reuse the same build commands in CI and in the release workflow. Test the packaged app with the bundled Tectonic engine. Smoke-test a sample `.tex` and `.rv` compile on each architecture. Include applicable third-party notices with the downloads.
- **Package and verify** each download with the version and architecture in its filename. If signing and notarization are configured, finish and verify them before hashing the final files. Produce a `SHA256SUMS` file for the exact downloads. Keep the signing status explicit in release notes.
- **Create a draft GitHub Release** for the existing tag only after every build and smoke test passes. Attach both downloads, the checksums, and the release notes. Build jobs use read-only repository access. Give `contents: write` only to the job that creates the draft and attaches assets. Pin workflow actions to reviewed commit SHAs and verify the checksum of the pinned Tectonic download.
- **Support a dry run** that exercises packaging and smoke tests without creating a version tag or GitHub Release. For a failed tagged run, rerun it after a transient failure. If the source needs a fix, merge the fix and tag a new version. A rerun can reuse an unpublished draft for the same tag.

## Review and publish

Before publishing, check the draft against the tagged commit and the successful Actions run. Confirm both downloads open on supported Macs, verify their checksums, and review the release notes. Publish after review. Published GitHub releases are immutable in this repository, so distribute corrections as a new version.

## References

- fzf demonstrates a tag-triggered release with checks for version consistency. [fzf release workflow](https://github.com/junegunn/fzf/blob/master/.github/workflows/release.yml)
- bat shows how to combine build and test results into a consistent CI check. [bat CI workflow](https://github.com/sharkdp/bat/blob/master/.github/workflows/CICD.yml)
- GitHub CLI documents parallel builds, packaging, signing, and release asset uploads. [GitHub CLI release process](https://github.com/cli/cli/blob/trunk/docs/release-process-deep-dive.md)
