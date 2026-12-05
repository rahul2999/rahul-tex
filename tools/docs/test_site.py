"""Check the strict build output at its GitHub Pages project path."""

import json
import unittest
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urljoin, urlsplit

ROOT = Path(__file__).resolve().parents[2]
SITE = ROOT / "site"
BASE = "https://rahul2999.github.io/rahul-tex/"


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.ids = set()
        self.links = []
        self.feed(path.read_text(encoding="utf-8"))
        self.close()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if "id" in attrs:
            self.ids.add(attrs["id"])
        for key in ("href", "src"):
            if attrs.get(key):
                self.links.append(attrs[key])


class PublishedSiteTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.pages = {path: Page(path) for path in SITE.rglob("*.html")}
        if SITE / "index.html" not in cls.pages:
            raise AssertionError("Build the site with python -m mkdocs build --strict first.")

    def check_destination(self, source, href):
        url = urlsplit(urljoin(source, href))
        base = urlsplit(BASE)
        if (url.scheme, url.netloc) != (base.scheme, base.netloc):
            return
        self.assertTrue(url.path.startswith(base.path), f"Link escapes project site: {url.path}")
        target = SITE / unquote(url.path[len(base.path):])
        if target.is_dir():
            target /= "index.html"
        self.assertTrue(target.is_file(), f"Missing {target}")
        if url.fragment and target in self.pages:
            self.assertIn(unquote(url.fragment), self.pages[target].ids, f"Missing anchor in {target}")

    def test_rendered_links(self):
        for path, page in self.pages.items():
            relative = path.relative_to(SITE).as_posix()
            source = urljoin(BASE, relative.removesuffix("index.html"))
            for href in page.links:
                with self.subTest(page=relative, link=href):
                    self.check_destination(source, href)

    def test_search_covers_all_pages(self):
        records = json.loads((SITE / "search/search_index.json").read_text(encoding="utf-8"))["docs"]
        locations = {record["location"] for record in records}
        for location in locations:
            with self.subTest(location=location):
                self.check_destination(BASE, location)
        for path in SITE.rglob("index.html"):
            with self.subTest(page=path):
                self.assertIn(path.relative_to(SITE).as_posix().removesuffix("index.html"), locations)

    def test_downloadable_examples_match_the_sources(self):
        for name in ("hello.tex", "hello.rv"):
            with self.subTest(example=name):
                self.assertEqual((SITE / "examples" / name).read_bytes(), (ROOT / "examples" / name).read_bytes())
