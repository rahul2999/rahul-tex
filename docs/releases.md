# Releasing Rahul TeX

This guide describes the release workflow to implement once the CLI can be built and packaged. The [design](design.md#first-release) defines the first release scope and supported platform targets.

## Prepare and tag a release

1. Prepare the CLI version and a dated changelog entry in a regular PR. Use the changelog as the source for release notes, including the supported platforms and any installation requirements.
2. After the PR merges, fetch `origin/main`. Pick the full SHA of a commit on `main` with a successful build and test run for that exact SHA. Confirm the CLI version, changelog and intended tag agree.
3. Create an annotated version tag on that commit. Show the user the tag, its target commit, and the checks for that commit. After the user reviews and explicitly approves the push, push only that tag to start the GitHub Actions release workflow.

Set `release_commit` to the full SHA that passed CI and `release_tag` to the approved tag name before creating the local tag.

```sh
release_commit=REPLACE_WITH_VERIFIED_COMMIT_SHA
release_tag=REPLACE_WITH_RELEASE_TAG
git fetch origin main &&
  git merge-base --is-ancestor "$release_commit" origin/main &&
  git tag -a "$release_tag" "$release_commit" -m "Rahul TeX $release_tag"
```

After the user has reviewed the tag and explicitly approved the push, run this in the same shell with `release_tag` still set.

```sh
git push origin "refs/tags/$release_tag"
```

## GitHub Actions

- **CI** builds and tests pull requests and pushes to `main`. Use a consistent check name so it can become a required check in the `main` ruleset after the workflow is running.
- **Validate the release tag** before packaging. Resolve the tag to its commit, confirm the commit is reachable from `origin/main`, and check the version against the CLI and changelog. Build the tagged commit even if `main` moves during the run.
- **Build and test the downloads** for each supported CLI platform and architecture. Reuse the same build commands in CI and in the release workflow. Follow the [cross-platform release checks](../tests/README.md#github-and-release-checks) for the packaged standalone CLI and VSIX. Verify that the CLI builds supported files without network access or an installed TeX distribution. Test the representative Overleaf ZIP workflow and report the tested OS and architecture combinations in the release notes. Include applicable third-party notices with the downloads.
- **Package and verify** each download with the version and architecture in its filename. If platform signing or notarization is configured, finish and verify them before hashing the final files. Produce a `SHA256SUMS` file for the exact downloads. Keep the signing status explicit in release notes.
- **Create a draft GitHub Release** for the existing tag only after every build and smoke test passes. Attach the CLI downloads, the verified VSIX, the checksums, and the release notes. Build jobs use read-only repository access. Give `contents: write` only to the job that creates the draft and attaches assets. Pin workflow actions to reviewed commit SHAs and build with the committed Rust dependency lockfile.
- **Support a dry run** that exercises packaging and smoke tests without creating a version tag or GitHub Release. For a failed tagged run, rerun it after a transient failure. If the source needs a fix, merge the fix and tag a new version. A rerun can reuse an unpublished draft for the same tag.

## Review and publish

Before publishing, check the draft against the tagged commit and the successful Actions run. Verify the downloads and checksums for the supported platforms, check the VSIX, and review the release notes. Publish after review. Published GitHub releases are immutable in this repository, so distribute corrections as a new version.
