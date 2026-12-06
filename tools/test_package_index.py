"""Exercise catalogue pinning and mirror fallback without external services."""
import hashlib
import importlib
import lzma
from pathlib import Path
import tempfile
import unittest
import zlib

index = importlib.import_module("prepare-package-index")


def catalogue(revision):
    record = (f"name notes\nrevision {revision}\ncontainersize 11\n"
              f"containerchecksum {'c' * 128}\nrunfiles size=1\n"
              " RELOC/tex/latex/notes/notes.sty\n")
    return lzma.compress(record.encode())


class PackageIndexTests(unittest.TestCase):
    def setUp(self):
        self.database = catalogue(42)
        self.snapshots = ["https://a.test/2025/final", "https://b.test/2025/final"]

    def test_refresh_pins_reproducible_sources_and_order(self):
        result = index.refresh(self.snapshots + [self.snapshots[0] + "/"], lambda _: self.database)
        header, entries = zlib.decompress(result).decode().split("\n\n")
        self.assertEqual(header.splitlines(), [hashlib.sha256(self.database).hexdigest(), *self.snapshots])
        self.assertEqual(entries, f"notes 42 11 {'c' * 128} tex/latex/notes/notes.sty\n")
        calls = []

        def fetch(url):
            calls.append(url)
            if url in index.REPOSITORIES:
                return catalogue(43)
            if url == self.snapshots[0]:
                raise OSError("temporarily unavailable")
            return self.database

        self.assertEqual(index.rebuild(result, None, fetch), result)
        self.assertEqual(calls, [*index.REPOSITORIES, *self.snapshots])
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp) / "catalogue.xz"
            source.write_bytes(self.database)
            self.assertEqual(index.rebuild(result, source), result)
            source.write_bytes(catalogue(43))
            with self.assertRaisesRegex(ValueError, "digest"):
                index.rebuild(result, source)

    def test_refresh_rejects_changed_pins_and_inconsistent_snapshots(self):
        for mismatch in [index.REPOSITORIES, self.snapshots[1:]]:
            with self.subTest(mismatch=mismatch):
                with self.assertRaisesRegex(ValueError, "differ"):
                    index.refresh(self.snapshots, lambda url: catalogue(43) if url in mismatch else self.database)
        for url in ["http://example.test/2025", index.REPOSITORIES[0]]:
            with self.assertRaisesRegex(ValueError, "immutable HTTPS"):
                index.refresh([url], lambda _: self.fail("unexpected download"))

    def test_truncated_catalogue_is_rejected(self):
        with self.assertRaises(ValueError):
            index.package_rows(self.database[:-5])


if __name__ == "__main__":
    unittest.main()
