import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

import run as bench


class RegisterValidation(unittest.TestCase):
    def test_checks_every_row_on_its_expected_page(self):
        _, text, _ = bench.fixture("register")
        pages = text.split("\f")
        self.assertEqual(len(pages), 3)
        for sheet, page in enumerate(pages):
            for index in range(1 + sheet * 12, 13 + sheet * 12):
                self.assertIn(f"Gauge {index:02} {40 + 3 * index}", page)

        expected = [bench.normalized(page) for page in pages]
        with TemporaryDirectory() as temp:
            pdf = Path(temp) / "register.pdf"
            pdf.write_bytes(b"fixture")
            tools = {"pdfinfo": "pdfinfo", "pdftotext": "pdftotext"}
            info = "Pages: 3\nPage size: 595.28 x 841.89 pts (A4)\n"
            with patch.object(bench, "run", side_effect=[info, text + "\f"]):
                self.assertEqual(bench.validate(pdf, expected, [], tools), (3, 7))
            reordered = "\f".join([pages[1], pages[0], pages[2]]) + "\f"
            with patch.object(bench, "run", side_effect=[info, reordered]):
                with self.assertRaisesRegex(RuntimeError, "page order"):
                    bench.validate(pdf, expected, [], tools)
