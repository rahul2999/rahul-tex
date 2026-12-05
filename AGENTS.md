# Rahul TeX agent instructions

Read [CONTRIBUTING.md](CONTRIBUTING.md), the [first-release design](docs/design.md), and the [test plan](tests/README.md) before changing the app. Follow any more specific instructions in the directory you edit.

## Review before pushing

Before any push, show the user the exact changes or commits, the checks you ran, and the destination. Wait for the user to review those changes and explicitly approve that push. This applies to all branches, tags, and history rewrites, including pushes made through tools or APIs. If the changes or destination change after approval, ask again before pushing.

## Branches and pull requests

1. Check the working tree and fetch `origin/main`. Create a fresh branch from that tip, with a short name that describes the work, such as `fix/pdf-preview`. Preserve existing user changes.
2. Keep the change focused. Inspect the diff and run the relevant checks. After the user reviews and approves the push, push the branch and open a pull request against `main`. Explain what changed and list the checks you ran.
3. Write a short PR title that describes the change, such as “Keep the last PDF after a failed build.” GitHub uses that title for the squash commit. Resolve review conversations and wait for required checks to pass before merging.
4. Squash-merge through GitHub when the work is ready and the user has authorized the merge. GitHub deletes the remote feature branch after the merge. Verify its removal, fetch with pruning, and return the local checkout to the latest `main` when it is safe to switch. Use a fresh branch for follow-up work.
5. Use pull requests for changes to `main`. Get explicit approval before rewriting shared history or changing branch protections.

## Tests and verification

- Add or update automated tests for behavior changes wherever practical. For a bug fix, cover the original failure with a regression test.
- Run focused checks while working and the relevant build, formatting, and test commands before merging. Use the repository's existing tools and fixtures where possible.
- For changes to file handling or compilation, cover both `.tex` and `.rv` as applicable. Use small fixtures and verify the actual output or error. Keep routine tests independent of package downloads when practical.
- For changes that are hard to automate, record the manual steps and what you observed. For documentation changes, check formatting, links, and any commands or examples you edit. State which checks you could not run and why.

## Project conventions

- Starting with the first published release, preserve released document, CLI and editor behavior in every subsequent version. Keep regression coverage for existing workflows when adding an alternative. Follow the [backward compatibility policy](docs/compatibility.md#backward-compatibility).
- Keep work specific to Rahul TeX. Do not consult, cite, or link to other projects as references or examples. Describe dependencies when needed to explain how Rahul TeX builds or runs.
- Build and maintain the compiler in Rahul TeX. Use libraries for focused tasks such as font handling, image decoding, and PDF serialization. Keep the released CLI self-contained. Do not bundle, invoke, or delegate compilation to another complete compiler, typesetter, or TeX distribution. Have the VS Code extension call the Rahul TeX CLI for builds and previews. Follow the design in [docs/design.md](docs/design.md) and reuse existing components before adding dependencies or configuration.
- Treat `.rv` as plain-text LaTeX. Resolve relative inputs from the source directory and preserve the last successful PDF if compilation fails.
- Keep shell escape disabled. Treat documents and compiler output as untrusted input, and follow [SECURITY.md](SECURITY.md) for private vulnerability reports.
- Update user-facing documentation and the [changelog](CHANGELOG.md) when behavior changes. Keep generated build output, local settings, and credentials out of Git.

## Releases

Create releases only when requested. The [release guide](docs/releases.md) describes the workflow. Prepare an annotated version tag on a verified `main` commit. Push the tag after the user reviews and explicitly approves it. Let GitHub Actions build and test the downloads from that tag, then verify the draft before publishing. Use a new version if a release needs a source correction.
