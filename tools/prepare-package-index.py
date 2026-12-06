"""Rebuild the pinned CTAN package index, or refresh it against a retained snapshot."""
import argparse
import hashlib
import lzma
from pathlib import Path
import re
from tempfile import NamedTemporaryFile
from urllib.parse import urlsplit
from urllib.request import urlopen
import zlib

ASSETS = Path(__file__).resolve().parents[1] / "assets"
OUTPUT = ASSETS / "package-index.zlib"
REPOSITORIES = [
    mirror + "/systems/texlive/tlnet"
    for mirror in (ASSETS / "ctan-mirrors.txt").read_text().splitlines()
]
DATABASE = "/tlpkg/texlive.tlpdb.xz"


def package_rows(database):
    styles = {}
    archives = {}
    limit = 64 * 1024 * 1024
    decoder = lzma.LZMADecompressor(format=lzma.FORMAT_XZ, memlimit=limit)
    text = decoder.decompress(database, max_length=limit + 1)
    if len(text) > limit or not decoder.eof or decoder.unused_data:
        raise ValueError("Invalid or oversized TeX Live catalogue")
    for record in text.decode().split("\n\n"):
        fields = dict(
            line.split(" ", 1)
            for line in record.splitlines()
            if line.startswith(("name ", "revision ", "containersize ", "containerchecksum "))
        )
        if "containerchecksum" not in fields:
            continue
        bundle = fields["name"]
        for path in re.findall(
            r"^ (?:RELOC/|texmf-dist/)(tex/(?:latex|generic)/[\w./+-]+\.sty)$",
            record,
            re.MULTILINE | re.ASCII,
        ):
            name = path.rsplit("/", 1)[-1][:-4]
            if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._+-]*", name):
                continue
            # Prefer the LaTeX tree, then the same-named bundle, then the shortest path.
            rank = (not path.startswith("tex/latex/"), bundle != name, path.count("/"), bundle, path)
            if name not in styles or rank < styles[name]:
                styles[name] = rank
        archives[bundle] = fields["revision"], fields["containersize"], fields["containerchecksum"]
    if not styles:
        raise ValueError("No runtime styles in the catalogue")
    grouped = {}
    for *_, bundle, path in styles.values():
        grouped.setdefault(bundle, []).append(path)
    rows = []
    for bundle, paths in sorted(grouped.items()):
        revision, size, checksum = archives[bundle]
        if not (revision.isascii() and revision.isdigit() and 0 < int(revision) <= 2**32 - 1
                and size.isascii() and size.isdigit() and int(size) > 0
                and re.fullmatch("[0-9a-f]{128}", checksum)
                and re.fullmatch(r"[A-Za-z0-9_.+-]+", bundle)):
            raise ValueError(f"Invalid archive metadata for {bundle}")
        rows.append(" ".join([bundle, revision, size, checksum, *sorted(paths)]))
    return "\n".join(rows) + "\n"


def encode(database, snapshots, rows):
    header = "\n".join([hashlib.sha256(database).hexdigest(), *snapshots])
    return zlib.compress(f"{header}\n\n{rows}".encode(), 9)


def download(repository):
    with urlopen(repository + DATABASE, timeout=20) as response:
        if urlsplit(response.geturl()).scheme != "https":
            raise ValueError("Expected an HTTPS catalogue")
        data = response.read(8 * 1024 * 1024 + 1)
        if len(data) > 8 * 1024 * 1024:
            raise ValueError("Compressed catalogue exceeds 8 MiB")
        return data


def from_mirrors(repositories, accept, fetch):
    failures = []
    for repository in repositories:
        try:
            return accept(fetch(repository))
        except (OSError, ValueError, lzma.LZMAError, EOFError) as error:
            failures.append(f"{repository}: {error}")
    raise ValueError("\n".join(failures))


def rebuild(index, local_file, fetch=download):
    header, _ = zlib.decompress(index).decode().split("\n\n", 1)
    digest, *snapshots = header.splitlines()

    def pinned(database):
        if hashlib.sha256(database).hexdigest() != digest:
            raise ValueError("Unexpected pinned catalogue digest")
        return encode(database, snapshots, package_rows(database))

    if local_file:
        return pinned(local_file.read_bytes())
    return from_mirrors([*REPOSITORIES, *snapshots], pinned, fetch)


def refresh(snapshots, fetch=download):
    snapshots = list(dict.fromkeys(url.rstrip("/") for url in snapshots))
    for url in snapshots:
        parts = urlsplit(url)
        if (parts.scheme != "https" or not parts.hostname or parts.username is not None
                or parts.query or parts.fragment or any(c.isspace() for c in url)
                or url in REPOSITORIES):
            raise ValueError(f"Expected an immutable HTTPS TeX Live snapshot: {url}")

    # Use the retained catalogue's exact bytes as the reproducible input. CTAN
    # mirrors can compress the same metadata differently or sync at different times.
    database = fetch(snapshots[0])
    rows = package_rows(database)
    for url in snapshots[1:]:
        if fetch(url) != database:
            raise ValueError(f"Snapshot catalogue differs: {url}")

    def matching(live):
        if package_rows(live) != rows:
            raise ValueError("CTAN and snapshot package pins differ")
        return encode(database, snapshots, rows)

    return from_mirrors(REPOSITORIES, matching, fetch)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("database", type=Path, nargs="?", help="local copy of the pinned catalogue")
    mode.add_argument("--refresh", metavar="SNAPSHOT_URL", nargs="+",
                      help="adopt CTAN's package pins after checking these immutable repositories")
    args = parser.parse_args()
    try:
        data = refresh(args.refresh) if args.refresh else rebuild(OUTPUT.read_bytes(), args.database)
        with NamedTemporaryFile(dir=OUTPUT.parent, delete=False) as temp:
            staged = Path(temp.name)
            try:
                temp.write(data)
                temp.close()
                staged.chmod(0o644)
                staged.replace(OUTPUT)
            finally:
                staged.unlink(missing_ok=True)
    except (OSError, ValueError, lzma.LZMAError, EOFError) as error:
        parser.exit(1, f"Package index: {error}\n")


if __name__ == "__main__":
    main()
