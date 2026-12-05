"""Publish existing project guides and keep their repository-relative links usable."""
from pathlib import Path
import posixpath
from urllib.parse import quote, unquote, urlsplit, urlunsplit

from markdown.extensions import Extension
from markdown.treeprocessors import Treeprocessor
from mkdocs.exceptions import PluginError
from mkdocs.structure.files import File

ROOT = Path(__file__).resolve().parents[2]
SOURCES = {
    "guides/vscode.md": "editors/vscode/README.md",
    "reference/benchmarks.md": "benchmarks/README.md",
    "project/testing.md": "tests/README.md",
    "project/contributing.md": "CONTRIBUTING.md",
    "project/changelog.md": "CHANGELOG.md",
    "examples/hello.tex": "examples/hello.tex",
    "examples/hello.rv": "examples/hello.rv",
}


class RepositoryLinks(Extension):
    """Resolve links against the original file before MkDocs validates page URLs."""

    def extendMarkdown(self, md):
        md.treeprocessors.register(SourceLinkProcessor(md, self), "repository-links", 1)


class SourceLinkProcessor(Treeprocessor):
    def __init__(self, md, links):
        super().__init__(md)
        self.links = links

    def run(self, root):
        for element in root.iter("a"):
            href = element.get("href", "")
            parts = urlsplit(href)
            if parts.scheme or parts.netloc or not parts.path or parts.path.startswith("/"):
                continue
            source = Path(self.links.page.abs_src_path)
            target = (source.parent / unquote(parts.path)).resolve()
            if target in self.links.pages:
                path = posixpath.relpath(self.links.pages[target], posixpath.dirname(self.links.page.src_uri))
                element.set("href", urlunsplit(("", "", path, parts.query, parts.fragment)))
            elif target.is_relative_to(self.links.docs_dir):
                # Includes virtual page paths. MkDocs validates these itself.
                continue
            elif target.is_relative_to(ROOT) and target.exists():
                kind = "tree" if target.is_dir() else "blob"
                path = quote(target.relative_to(ROOT).as_posix())
                url = f"{self.links.repo_url}/{kind}/main/{path}"
                element.set("href", urlunsplit(urlsplit(url)._replace(query=parts.query, fragment=parts.fragment)))
            else:
                raise PluginError(f"{source.relative_to(ROOT)}: missing repository link {href!r}")


links = RepositoryLinks()


def on_config(config):
    config.markdown_extensions.append(links)
    links.repo_url = config.repo_url.rstrip("/")
    links.docs_dir = Path(config.docs_dir).resolve()


def on_files(files, config):
    for site_path, source in SOURCES.items():
        files.append(File.generated(config, site_path, abs_src_path=str(ROOT / source)))
    links.pages = {Path(f.abs_src_path).resolve(): f.src_uri for f in files if f.abs_src_path}


def on_page_markdown(markdown, page, **kwargs):
    links.page = page.file
