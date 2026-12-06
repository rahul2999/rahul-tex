"""Prepare, smoke-test and assemble Rahul TeX release downloads. Run at the repo root."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile

DIST = Path("dist")
TARGETS = {
    "aarch64-apple-darwin": "macos-arm64",
    "x86_64-apple-darwin": "macos-x64",
    "x86_64-unknown-linux-gnu": "linux-x64",
    "x86_64-pc-windows-msvc": "windows-x64",
}


def cli_version():
    return tomllib.loads(Path("Cargo.toml").read_text("utf-8"))["package"]["version"]


def extension():
    return json.loads(Path("editors/vscode/package.json").read_text("utf-8"))


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def changelog(version):
    heading = rf"^## (?:{re.escape(version)}|\[{re.escape(version)}\]) - \d{{4}}-\d{{2}}-\d{{2}}[ \t]*$"
    text = Path("CHANGELOG.md").read_text("utf-8")
    match = re.search(heading, text, re.MULTILINE)
    if match:
        section = re.split(r"^## ", text[match.end():], maxsplit=1, flags=re.MULTILINE)[0].strip()
        if section:
            return section
    raise ValueError(f"Add a dated, nonempty CHANGELOG.md section for {version}")


def prepare(tag, source_sha):
    commit = git("rev-parse", "--verify", f"{source_sha}^{{commit}}")
    if git("rev-parse", "HEAD") != commit:
        raise ValueError("Checkout differs from the triggering commit")
    version = cli_version()
    if tag:
        if tag != f"v{version}":
            raise ValueError(f"Expected v{version} for the CLI version in Cargo.toml")
        if git("rev-parse", "--verify", f"refs/tags/{tag}^{{commit}}") != commit:
            raise ValueError("Tag no longer points to the triggering commit")
        subprocess.run(["git", "merge-base", "--is-ancestor", commit, "refs/remotes/origin/main"], check=True)
    if tag or "-" not in version:
        changelog(version)
    values = {"commit": commit, "version": version, "plugin": extension()["version"]}
    for key in ("version", "plugin"):
        if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?", values[key]):
            raise ValueError(f"Unsupported release version: {values[key]}")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        for name, value in values.items():
            print(f"{name}={value}", file=output)


def archive_name(target):
    suffix = ".zip" if target.endswith("msvc") else ".tar.gz"
    return f"rahul-tex-{cli_version()}-{TARGETS[target]}{suffix}"


def package_cli(target):
    name = "rahul-tex.exe" if target.endswith("msvc") else "rahul-tex"
    binary = Path("target", target, "release", name).resolve()
    DIST.mkdir(exist_ok=True)
    archive = DIST / archive_name(target)
    # Exercise the copy extracted from the actual release archive on its native OS.
    unpacked = Path("target", "release-smoke", TARGETS[target])
    unpacked.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        stage = Path(temp)
        shutil.copy2(binary, stage / name)
        shutil.copyfile("LICENSE", stage / "LICENSE")
        (stage / "THIRD-PARTY-NOTICES.txt").write_bytes(subprocess.check_output([binary, "--licenses"]))
        members = sorted(stage.iterdir())
        if archive.suffix == ".zip":
            with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as output:
                for member in members:
                    output.write(member, member.name)
            with zipfile.ZipFile(archive) as packed:
                packed.extractall(unpacked)
        else:
            with tarfile.open(archive, "w:gz") as output:
                for member in members:
                    output.add(member, arcname=member.name)
            with tarfile.open(archive, "r:gz") as packed:
                packed.extractall(unpacked, filter="data")
        installed = (unpacked / name).resolve()
        env = {**os.environ, "PATH": ""}
        actual = subprocess.check_output([installed, "--version"], env=env, text=True).strip()
        if actual != f"rahul-tex {cli_version()}":
            raise ValueError(f"Wrong packaged CLI version: {actual}")
        pdfs = []
        for ext in ("tex", "rv"):
            source = stage / f"hello.{ext}"
            shutil.copyfile(f"examples/hello.{ext}", source)
            subprocess.run([installed, "build", source.name], cwd=stage, env=env, check=True)
            pdf = source.with_suffix(".pdf")
            pdfs.append(pdf.read_bytes())
            pdf.unlink()
        if not pdfs[0].startswith(b"%PDF-") or pdfs[0] != pdfs[1]:
            raise ValueError("The packaged CLI must build identical PDFs from both examples")
    print(archive)


def bundle(tag):
    manifest = extension()
    version = manifest["version"]
    editor_version = manifest["engines"]["vscode"].removeprefix("^")
    vsix = DIST / f"rahul-tex-{version}.vsix"
    names = sorted([archive_name(target) for target in TARGETS] + [vsix.name])
    if sorted(p.name for p in DIST.iterdir()) != names:
        raise ValueError(f"Expected exactly these five downloads: {names}")
    with zipfile.ZipFile(vsix) as packed:
        pkg = json.loads(packed.read("extension/package.json"))
        if pkg["name"] != "rahul-tex" or pkg["version"] != version or packed.testzip():
            raise ValueError("Invalid VSIX or unexpected plugin version")
    checksums = [hashlib.sha256((DIST / n).read_bytes()).hexdigest() + "  " + n for n in names]
    (DIST / "SHA256SUMS").write_text("\n".join(checksums) + "\n", encoding="utf-8")
    notes = "Manual packaging dry run." if not tag else ""
    if tag or "-" not in cli_version():
        notes = (notes + "\n\n" + changelog(cli_version())).strip()
    notes += (
        "\n\nCLI downloads include macOS arm64 and x64, Linux x64 (GNU) and Windows x64. "
        "Extract the archive for your platform and put the executable on PATH. "
        f"Install the VSIX in desktop VS Code {editor_version} or later. "
        "These builds have no Developer ID signature, Apple notarization or Windows publisher signature. "
        "Verify downloads against SHA256SUMS.\n"
    )
    (DIST / "RELEASE_NOTES.md").write_text(notes, encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    check = commands.add_parser("prepare")
    check.add_argument("--tag", default="")
    check.add_argument("--sha", required=True)
    package = commands.add_parser("cli")
    package.add_argument("target", choices=TARGETS)
    collect = commands.add_parser("bundle")
    collect.add_argument("--tag", default="")
    args = parser.parse_args()
    if args.command == "prepare":
        prepare(args.tag, args.sha)
    elif args.command == "cli":
        package_cli(args.target)
    else:
        bundle(args.tag)
