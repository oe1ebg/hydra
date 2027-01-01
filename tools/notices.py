#!/usr/bin/env python3
"""Generates THIRD-PARTY-NOTICES.txt: the crates of the program hydra and their licence texts.

The crate set is the union of the normal (not dev, not build) dependency graph of the package `hydra` for each
of the three release targets, read from `cargo metadata --locked --filter-platform <target>`. The output does not
depend on the host: it is sorted, has LF line endings and holds no absolute path, host name or time stamp.

Usage:
  notices.py [--output FILE]      write the notices (default: THIRD-PARTY-NOTICES.txt at the repository root)
  notices.py --covers FILE        check that every crate of `cargo tree -p hydra -e normal` is named in FILE
The Python standard library only.
"""
import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LICENSES = Path(__file__).resolve().parent / "licenses"
PACKAGE = "hydra"
TARGETS = [
    "aarch64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu",
]
KIT_URL = "https://github.com/oe1ebg/rigpack"
TEXT_PREFIXES = ("license", "licence", "copying", "notice", "unlicense", "copyright")
TEXT_SKIP_SUFFIXES = (".rs", ".toml", ".json", ".py", ".sh", ".yml", ".yaml", ".lock")
HEADER = """\
Third-party notices for the program hydra

The program hydra links the crates that this file lists. Each crate is under the licence that the list names.
The texts of these licences follow the list. The list is the union of the normal dependencies for the release
targets {targets}.
It is generated: `just notices` writes this file again, and tools/ci.sh checks that it is up to date.
"""


# Author addresses in copyright lines are left out: the file is public and the address is not part of the licence.
EMAIL = re.compile(r"\s*<?[\w.+-]+@[\w-]+(?:\.[\w-]+)+>?")
EMAIL_GAP = re.compile(r"\s+$")


class NoticesError(Exception):
    pass


def normal_closure(metadata, package_name=PACKAGE):
    """Returns the packages (dicts of the metadata) that `package_name` needs as normal dependencies."""
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    roots = [p["id"] for p in metadata["packages"] if p["name"] == package_name and p.get("source") is None]
    if len(roots) != 1:
        raise NoticesError(f"the metadata must have exactly one workspace package named {package_name}")
    seen = set()
    todo = [roots[0]]
    while todo:
        pid = todo.pop()
        if pid in seen:
            continue
        seen.add(pid)
        for dep in nodes[pid]["deps"]:
            kinds = dep.get("dep_kinds") or [{"kind": None}]
            if any(k.get("kind") is None for k in kinds):
                todo.append(dep["pkg"])
    return [packages[pid] for pid in seen]


def source_kind(package):
    source = package.get("source")
    if source is None:
        return "this workspace"
    if source.startswith("registry+"):
        return "crates.io" if "crates.io" in source else source.split("+", 1)[1]
    if source.startswith("git+"):
        url = re.split(r"[?#]", source[4:], maxsplit=1)[0]
        return f"the rigpack kit ({url})" if url == KIT_URL else f"git ({url})"
    return source


def license_ids(expression):
    """The licence ids of an SPDX expression, in order, without the operators."""
    words = re.split(r"[\s()/]+", expression or "")
    return [w for w in words if w and w not in ("AND", "OR", "WITH")]


def find_root(package_dir):
    """The root of the checkout of a git package or of the workspace: the nearest folder that holds a workspace manifest."""
    for folder in [package_dir, *list(package_dir.parents)[:4]]:
        manifest = folder / "Cargo.toml"
        if manifest.is_file() and re.search(r"^\[workspace\]", manifest.read_text(errors="replace"), re.M):
            return folder
    return package_dir


def normalise(raw):
    text = raw.decode("utf-8", errors="replace").replace("\r\n", "\n").replace("\r", "\n")
    text = EMAIL.sub("", text)
    lines = [EMAIL_GAP.sub("", line).rstrip() for line in text.split("\n")]
    while lines and not lines[-1]:
        lines.pop()
    while lines and not lines[0]:
        lines.pop(0)
    return "\n".join(lines) + "\n" if lines else ""


def text_files(folder):
    found = []
    if not folder.is_dir():
        return found
    for path in sorted(folder.iterdir(), key=lambda p: p.name):
        name = path.name.lower()
        if path.is_file() and name.startswith(TEXT_PREFIXES) and not name.endswith(TEXT_SKIP_SUFFIXES):
            text = normalise(path.read_bytes())
            if text:
                found.append(text)
    return found


def texts_of(package, licenses_dir):
    """The licence texts of a package: its own files, else the standard texts of its licence ids."""
    package_dir = Path(package["manifest_path"]).parent
    folders = [package_dir]
    if package.get("source") is None or package["source"].startswith("git+"):
        root = find_root(package_dir)
        if root != package_dir:
            folders.append(root)
    texts = []
    for folder in folders:
        for text in text_files(folder):
            if text not in texts:
                texts.append(text)
    if texts:
        return texts
    for lid in license_ids(package.get("license")):
        standard = licenses_dir / f"{lid}.txt"
        if standard.is_file():
            text = normalise(standard.read_bytes())
            if text not in texts:
                texts.append(text)
    if not texts:
        raise NoticesError(
            f"the crate {package['name']} {package['version']} has no licence file and no standard text "
            f"for its licence {package.get('license')!r} in {licenses_dir.name}/")
    return texts


def render(packages, licenses_dir=LICENSES, targets=TARGETS):
    """The text of the notices file for a list of metadata packages."""
    unique = {}
    for p in packages:
        unique[(p["name"], p["version"])] = p
    ordered = [unique[k] for k in sorted(unique)]
    out = [HEADER.format(targets=", ".join(targets))]
    out.append("Crates\n======\n")
    by_text = {}
    for p in ordered:
        label = f"{p['name']} {p['version']}"
        out.append(f"{label}\n    source:  {source_kind(p)}\n    licence: {p.get('license') or 'none declared'}\n")
        for text in texts_of(p, licenses_dir):
            by_text.setdefault(text, []).append(label)
    out.append("Licence texts\n=============\n")
    blocks = sorted(by_text.items(), key=lambda kv: (kv[1], kv[0]))
    for n, (text, users) in enumerate(blocks, 1):
        digest = hashlib.sha256(text.encode()).hexdigest()[:12]
        out.append(f"--- text {n} (sha256 {digest}) ---\nUsed by: {', '.join(users)}\n\n{text}")
    return "\n".join(out)


def load_metadata(target):
    run = subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target],
        cwd=ROOT, capture_output=True, text=True)
    if run.returncode != 0:
        raise NoticesError(f"cargo metadata failed for {target}:\n{run.stderr.strip()}")
    return json.loads(run.stdout)


def generate(metadata_by_target=None, licenses_dir=LICENSES):
    if metadata_by_target is None:
        metadata_by_target = [load_metadata(t) for t in TARGETS]
    packages = [p for m in metadata_by_target for p in normal_closure(m)]
    return render(packages, licenses_dir)


def tree_crates():
    run = subprocess.run(["cargo", "tree", "--locked", "-p", PACKAGE, "-e", "normal", "--prefix", "none"],
                         cwd=ROOT, capture_output=True, text=True)
    if run.returncode != 0:
        raise NoticesError(f"cargo tree failed:\n{run.stderr.strip()}")
    return parse_tree(run.stdout)


def parse_tree(text):
    """The (name, version) pairs of the output of `cargo tree --prefix none`."""
    return sorted({m.groups() for m in (re.match(r"^(\S+) v(\S+)", l) for l in text.splitlines()) if m})


def missing_from(notices, crates):
    """The crates (name, version) whose entry line is not in the notices text."""
    lines = set(notices.splitlines())
    return [(n, v) for n, v in crates if f"{n} {v}" not in lines]


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--output", default=str(ROOT / "THIRD-PARTY-NOTICES.txt"))
    ap.add_argument("--covers", metavar="FILE", help="check that FILE names every crate of `cargo tree`")
    args = ap.parse_args(argv)
    try:
        if args.covers:
            missing = missing_from(Path(args.covers).read_text(), tree_crates())
            for n, v in missing:
                print(f"notices: {n} {v} is in `cargo tree -p {PACKAGE} -e normal` but not in the notices",
                      file=sys.stderr)
            if missing:
                return 1
            print("notices: every crate of the normal dependency tree is named")
            return 0
        text = generate()
    except NoticesError as e:
        print(f"notices: {e}", file=sys.stderr)
        return 1
    with open(args.output, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
