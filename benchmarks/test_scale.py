"""Scale workloads have an independent per-page content and geometry oracle."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import run as bench


class SurveyVolumes(unittest.TestCase):
    def test_all_requested_volumes_have_unique_complete_sheets(self):
        self.assertEqual(bench.SCALE_PAGES, (50, 100, 500, 1000))
        for count in bench.SCALE_PAGES:
            with self.subTest(count=count):
                sources, text, _ = bench.fixture(f"sheets-{count}")
                self.assertEqual(sources["tex"].count(r"\newpage"), count - 1)
                self.assertEqual(sources["typ"].count("#pagebreak()"), count - 1)
                pages = text.split("\f")
                self.assertEqual(len(pages), count)
                for sheet, page in enumerate(pages, 1):
                    self.assertTrue(page.startswith(f"Survey sheet {sheet} "))
                    for index in range(6 * (sheet - 1), 6 * sheet):
                        self.assertIn(f"Station {index + 1}.", page)
                        self.assertIn(f"reading {1701 + index} ", page)

    def test_rejects_misplaced_or_duplicated_text_on_a_late_page(self):
        _, text, _ = bench.fixture("sheets-1000")
        pages = text.split("\f")
        expected = [bench.normalized(page) for page in pages]
        pages[-1] = pages[-2]
        info = "Pages: 1000\nPage size: 595.28 x 841.89 pts (A4)\n"
        tools = {"pdfinfo": "info", "pdftotext": "text"}
        with TemporaryDirectory() as folder:
            pdf = Path(folder, "fixture.pdf")
            pdf.write_bytes(b"fixture")
            with patch.object(bench, "run", side_effect=[info, "\f".join(pages)]):
                with self.assertRaisesRegex(RuntimeError, "page 1000"):
                    bench.validate(pdf, expected, [], tools)

    def test_scale_validation_checks_geometry_after_text_matches(self):
        info = "Pages: 2\nPage size: 595.28 x 841.89 pts (A4)\n"
        tools = {"pdfinfo": "info", "pdftotext": "text"}
        with TemporaryDirectory() as folder:
            pdf = Path(folder, "fixture.pdf")
            pdf.write_bytes(b"fixture")
            with patch.object(bench, "run", side_effect=[info, "One\fTwo\f"]):
                with patch.object(bench, "verify_page_geometry") as check:
                    bench.validate(pdf, ["One", "Two"], [], tools, check_geometry=True)
                    check.assert_called_once_with(pdf, 2, tools)

    def test_geometry_checks_each_page_and_word(self):
        def xml(second_width="595.28", x="62.4", right="199", bottom="145"):
            return (f'<doc><page width="595.28" height="841.89"><word xMin="62" xMax="108" yMin="64" yMax="77">Survey</word></page>'
                    f'<page width="{second_width}" height="841.89"><word xMin="{x}" xMax="108" yMin="64" yMax="77">Survey</word>'
                    f'<word xMin="129" xMax="{right}" yMin="130" yMax="{bottom}">Final</word></page></doc>')
        with patch.object(bench, "run", return_value=xml()):
            bench.verify_page_geometry("report.pdf", 2, {"pdftotext": "pdftotext"})
        for bad in (xml(second_width="612"), xml(x="72"), xml(right="550"), xml(bottom="840")):
            with self.subTest(bad=bad), patch.object(bench, "run", return_value=bad):
                with self.assertRaisesRegex(RuntimeError, "page 2"):
                    bench.verify_page_geometry("report.pdf", 2, {"pdftotext": "pdftotext"})
