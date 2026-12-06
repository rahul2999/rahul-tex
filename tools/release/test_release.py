"""Exercise release eligibility against a real, disposable Git history."""
import contextlib
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import release


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        directory = self.enterContext(tempfile.TemporaryDirectory())
        self.enterContext(contextlib.chdir(directory))
        self.output = Path(directory, "output")
        self.enterContext(patch.dict(os.environ, GITHUB_OUTPUT=str(self.output)))
        release.git("init", "-q", "-b", "main")
        release.git("config", "user.name", "Release Test")
        release.git("config", "user.email", "release@example.invalid")
        release.git("config", "commit.gpgSign", "false")
        release.git("config", "tag.gpgSign", "false")
        Path("Cargo.toml").write_text('[package]\nversion = "1.2.0"\n')
        Path("editors/vscode").mkdir(parents=True)
        Path("editors/vscode/package.json").write_text('{"name":"rahul-tex","version":"0.2.0","engines":{"vscode":"^1.149.0"}}')
        Path("CHANGELOG.md").write_text("## Unreleased\n\n## 1.2.0 - 2026-01-01\n\nAdded tables.\n\n## 1.1.0 - 2025-12-01\n\nPrevious work.\n")
        release.git("add", ".")
        release.git("commit", "-qm", "Prepare release")
        self.commit = release.git("rev-parse", "HEAD")
        release.git("tag", "-a", "v1.2.0", "-m", "Version 1.2.0")
        release.git("update-ref", "refs/remotes/origin/main", self.commit)

    def test_accepts_annotated_tag_on_older_main_commit(self):
        release.git("commit", "--allow-empty", "-qm", "Later on main")
        release.git("update-ref", "refs/remotes/origin/main", "HEAD")
        release.git("checkout", "-q", "--detach", self.commit)
        release.prepare("v1.2.0", release.git("rev-parse", "refs/tags/v1.2.0"))
        self.assertIn(f"commit={self.commit}\n", self.output.read_text())
        self.assertEqual(release.changelog("1.2.0"), "Added tables.")

    def test_rejects_off_main_even_when_version_matches(self):
        release.git("checkout", "-qb", "work")
        release.git("commit", "--allow-empty", "-qm", "Only on work")
        release.git("tag", "-f", "v1.2.0")
        with self.assertRaises(subprocess.CalledProcessError):
            release.prepare("v1.2.0", "HEAD")
        self.assertFalse(self.output.exists())
        # Dispatch on the same branch can package without creating a release.
        release.prepare("", "HEAD")
        self.assertIn("plugin=0.2.0", self.output.read_text())

    def test_rejects_wrong_version_moved_tag_and_missing_notes(self):
        with self.assertRaisesRegex(ValueError, "Expected v1.2.0"):
            release.prepare("v2.0.0", "HEAD")
        Path("CHANGELOG.md").write_text("## Unreleased\n")
        with self.assertRaisesRegex(ValueError, "dated"):
            release.prepare("v1.2.0", "HEAD")
        release.git("commit", "-qam", "Different commit")
        with self.assertRaisesRegex(ValueError, "Tag no longer points"):
            release.prepare("v1.2.0", "HEAD")

    def test_stable_rehearsal_requires_notes_and_development_rehearsal_accepts_unreleased(self):
        Path("CHANGELOG.md").write_text("## Unreleased\n")
        with self.assertRaisesRegex(ValueError, "dated"):
            release.prepare("", "HEAD")
        Path("Cargo.toml").write_text('[package]\nversion = "1.2.0-dev"\n')
        release.prepare("", "HEAD")
        self.assertIn("version=1.2.0-dev", self.output.read_text())

    def test_requires_all_downloads_and_hashes_the_exact_bytes(self):
        release.DIST.mkdir()
        for target in release.TARGETS:
            archive = release.DIST / release.archive_name(target)
            archive.write_bytes(target.encode())
        with self.assertRaisesRegex(ValueError, "five downloads"):
            release.bundle("v1.2.0")
        vsix = release.DIST / "rahul-tex-0.2.0.vsix"
        with zipfile.ZipFile(vsix, "w") as package:
            package.write("editors/vscode/package.json", "extension/package.json")
        release.bundle("v1.2.0")
        lines = (release.DIST / "SHA256SUMS").read_text().splitlines()
        self.assertEqual(len(lines), 5)
        for line in lines:
            digest, name = line.split("  ")
            self.assertEqual(digest, hashlib.sha256((release.DIST / name).read_bytes()).hexdigest())
        self.assertIn("Added tables.", (release.DIST / "RELEASE_NOTES.md").read_text())
