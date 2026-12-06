"""Build the style index from the frozen TeX Live 2025 tlnet-final/tlpkg/texlive.tlpdb.xz."""
import hashlib
import lzma
from pathlib import Path
import re
import sys
import zlib

CATALOG_SHA256 = "56df038e9070a3d587eeceb5def3f154b2cacccef36d4295bb49e0618977c34a"
OUTPUT = Path(__file__).resolve().parents[1] / "assets/package-index.zlib"


def build(database):
    if hashlib.sha256(database).hexdigest() != CATALOG_SHA256:
        raise ValueError("Unexpected TeX Live catalogue digest")
    styles = {}
    archives = {}
    for record in lzma.decompress(database).decode().split("\n\n"):
        fields = dict(
            line.split(" ", 1)
            for line in record.splitlines()
            if line.startswith(("name ", "containersize ", "containerchecksum "))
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
        archives[bundle] = fields["containersize"], fields["containerchecksum"]
    grouped = {}
    for *_, bundle, path in styles.values():
        grouped.setdefault(bundle, []).append(path)
    rows = [
        " ".join([bundle, *archives[bundle], *sorted(paths)])
        for bundle, paths in sorted(grouped.items())
    ]
    return zlib.compress(("\n".join(rows) + "\n").encode(), 9)


if __name__ == "__main__":
    OUTPUT.write_bytes(build(Path(sys.argv[1]).read_bytes()))
