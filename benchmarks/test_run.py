import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import run as bench


class BenchmarkValidation(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.pdf = Path(temp.name) / "article.pdf"
        self.pdf.write_bytes(b"fixture")
        self.tools = {"pdfinfo": "pdfinfo", "pdftotext": "pdftotext"}
        self.info = "Pages: 1\nPage size: 595.28 x 841.89 pts (A4)\n"

    def test_accepts_line_end_hyphenation_and_compatibility_ligatures(self):
        with patch.object(bench, "run", side_effect=[self.info, "A ﬁeld meas-\nurement."]):
            self.assertEqual(bench.validate(self.pdf, "Afieldmeasurement.", [], self.tools), (1, 7))

    def test_rejects_missing_source_text(self):
        with patch.object(bench, "run", side_effect=[self.info, "First."]):
            with self.assertRaisesRegex(RuntimeError, "complete fixture"):
                bench.validate(self.pdf, "First.Second.", [], self.tools)

    def test_rejects_incorrect_link_target(self):
        with patch.object(bench, "run", side_effect=[
            self.info, "Tides", " 1 Annotation https://example.org/wrong\n",
        ]):
            with self.assertRaisesRegex(RuntimeError, "link destinations"):
                bench.validate(self.pdf, "Tides", ["https://example.org/tides"], self.tools)

    def test_rejects_wrong_paper_size(self):
        with patch.object(bench, "run", return_value="Pages: 1\nPage size: 612 x 792 pts\n"):
            with self.assertRaisesRegex(RuntimeError, "A4 PDF"):
                bench.validate(self.pdf, "Tides", [], self.tools)


if __name__ == "__main__":
    unittest.main()
