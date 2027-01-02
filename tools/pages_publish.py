#!/usr/bin/env python3
"""Publishes the Pages site to the branch gh-pages through plain git (capability product-web, H14.28, H14.30, H14.35).

  pages_publish.py entries --out FILE [--repo DIR] [--remote NAME]
      writes the JSON list of the entries of gh-pages (an empty list when the branch does not exist)
  pages_publish.py apply --ops FILE [--archive FILE] [--message-out FILE] [--repo DIR] [--remote NAME]
      unpacks the archive as data, checks the page, applies the operations as one orphan commit and pushes it
  pages_publish.py unpack ARCHIVE DEST
      unpacks an archive as data

Exit codes: 0 done, 1 error, 2 refused input (operations, archive), 3 the site is full, 4 a release page exists
already, 5 the push lost the race too often, 6 the check of the built page failed.
The push names the commit it replaces with --force-with-lease, never a bare force. The script runs nothing from the
archive: the archive is data.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

import pages_index

HERE = Path(__file__).resolve().parent
BRANCH = "gh-pages"
DEFAULT_LIMIT_MB = 900
TRIES = 4
MAX_FILES = 20000
MAX_BYTES = 512 * 1024 * 1024
ENTRY_RE = pages_index.ENTRY_RE
LIMIT_RE = re.compile(r"[1-9][0-9]{0,5}")

EXIT_REFUSED, EXIT_FULL, EXIT_EXISTS, EXIT_RACE, EXIT_CHECK = 2, 3, 4, 5, 6

# Names that git reads as control files: no path part of a page may equal one of them (case ignored).
CONTROL_NAMES = frozenset((".git", ".gitattributes", ".gitmodules", ".gitignore"))
FILE_MODE = "100644"


def has_control_part(parts):
    """True when a path part is a git control file name, with case ignored."""
    return any(p.lower() in CONTROL_NAMES for p in parts)


def check_tree_modes(listing):
    """Refuses a recursive tree listing (`git ls-tree -r -z`) with an entry whose mode is not 100644."""
    for record in listing.split("\0"):
        if record and record.split(" ", 1)[0] != FILE_MODE:
            raise Stop(EXIT_REFUSED, "the tree has an entry that is not a plain file")


class Stop(Exception):
    """A run that ends with an exit code and a message."""

    def __init__(self, code, message):
        super().__init__(message)
        self.code = code


def limit_mb(value):
    """The size limit in MiB: a positive decimal integer, and the default for any other value."""
    if isinstance(value, str) and LIMIT_RE.fullmatch(value):
        return int(value)
    return DEFAULT_LIMIT_MB


def safe_unpack(archive, dest, max_files=MAX_FILES, max_bytes=MAX_BYTES):
    """Unpacks a tar archive as data. Refuses the whole archive, before it writes anything, for a member that is not
    a regular file or a directory, for an absolute path, a path with '..', too many files or too many bytes."""
    dest = Path(dest)
    try:
        tar = tarfile.open(archive, "r:*")
    except (tarfile.TarError, OSError) as error:
        raise Stop(EXIT_REFUSED, f"the archive cannot be read: {error}")
    with tar:
        members = []
        total = 0
        try:
            for member in tar:
                members.append(member)
                if len(members) > max_files:
                    raise Stop(EXIT_REFUSED, "the archive has too many members")
                if member.type not in (tarfile.REGTYPE, tarfile.AREGTYPE, tarfile.DIRTYPE):
                    raise Stop(EXIT_REFUSED, "the archive has a member that is not a regular file or a directory")
                name = member.name
                if name.startswith("/") or "\\" in name or "\0" in name or re.match(r"^[A-Za-z]:", name):
                    raise Stop(EXIT_REFUSED, "the archive has an absolute path")
                if ".." in name.split("/"):
                    raise Stop(EXIT_REFUSED, "the archive has a path with '..'")
                if has_control_part(name.split("/")):
                    raise Stop(EXIT_REFUSED, "the archive has a git control file")
                if member.isreg():
                    total += member.size
                    if total > max_bytes:
                        raise Stop(EXIT_REFUSED, "the archive is too large")
        except tarfile.TarError as error:
            raise Stop(EXIT_REFUSED, f"the archive cannot be read: {error}")
        dest.mkdir(parents=True, exist_ok=True)
        root = dest.resolve()
        plan = []
        for member in members:
            parts = [p for p in member.name.split("/") if p not in ("", ".")]
            if not parts:
                continue
            target = root.joinpath(*parts)
            if root not in target.resolve().parents and target.resolve() != root:
                raise Stop(EXIT_REFUSED, "the archive has a path outside the target")
            plan.append((member, target))
        for member, target in plan:
            if member.isdir():
                target.mkdir(parents=True, exist_ok=True)
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            if target.is_symlink():
                raise Stop(EXIT_REFUSED, "the archive writes through a link")
            source = tar.extractfile(member)
            with open(target, "wb") as out:
                shutil.copyfileobj(source, out)
            os.chmod(target, 0o644)


def entries_of_tree(tree):
    """The entries that a tree holds: main, pr/N and release/TAG (a directory each)."""
    tree = Path(tree)
    found = []
    if (tree / "main").is_dir():
        found.append("main")
    for group in ("pr", "release"):
        base = tree / group
        if base.is_dir():
            for child in sorted(base.iterdir()):
                entry = f"{group}/{child.name}"
                if child.is_dir() and ENTRY_RE.fullmatch(entry):
                    found.append(entry)
    return found


def tree_sizes(tree):
    """Bytes of each entry, and the total of the tree."""
    tree = Path(tree)

    def size(path):
        return sum(p.stat().st_size for p in path.rglob("*") if p.is_file())

    sizes = {e: size(tree / e) for e in entries_of_tree(tree)}
    return sizes, size(tree)


def git(repo, *args, env=None, check=True):
    result = subprocess.run(
        ["git", "-C", str(repo), "-c", "commit.gpgsign=false", *args],
        env=env, capture_output=True, text=True,
    )
    if check and result.returncode != 0:
        raise Stop(1, f"git {args[0]} failed: {result.stderr.strip()}")
    return result


def git_in_tree(repo, tree, *args, env=None):
    """Runs git with the repository of `repo` and the work tree `tree`, from inside the tree."""
    gitdir = git(repo, "rev-parse", "--absolute-git-dir").stdout.strip()
    result = subprocess.run(
        ["git", "--git-dir", gitdir, "--work-tree", str(tree), "-c", "commit.gpgsign=false", *args],
        cwd=str(tree), env=env, capture_output=True, text=True,
    )
    if result.returncode != 0:
        raise Stop(1, f"git {args[0]} failed: {result.stderr.strip()}")
    return result


def identity_env():
    env = dict(os.environ)
    name = os.environ.get("PAGES_GIT_NAME", "pages-bot")
    mail = "@".join((name, "invalid"))
    for who in ("AUTHOR", "COMMITTER"):
        env[f"GIT_{who}_NAME"] = name
        env[f"GIT_{who}_EMAIL"] = mail
    return env


def remote_state(repo, remote):
    """The commit of gh-pages on the remote, fetched into the repository, or None when the branch does not exist."""
    listing = git(repo, "ls-remote", "--heads", remote, f"refs/heads/{BRANCH}").stdout.strip()
    if not listing:
        return None
    git(repo, "fetch", "--no-tags", remote, f"refs/heads/{BRANCH}")
    return git(repo, "rev-parse", "FETCH_HEAD").stdout.strip()


def entries_on_remote(repo, remote):
    sha = remote_state(repo, remote)
    if sha is None:
        return []
    names = git(repo, "ls-tree", "-r", "--name-only", sha).stdout.splitlines()
    found = set()
    for name in names:
        parts = name.split("/")
        for candidate in (parts[0], "/".join(parts[:2])):
            if ENTRY_RE.fullmatch(candidate):
                found.add(candidate)
    return sorted(found)


def check_page(source):
    """The check of the built page, from the scripts of the checkout that runs this script."""
    result = subprocess.run(
        [sys.executable, "-B", str(HERE / "check_web_build.py"), "built", str(source)],
        capture_output=True, text=True,
    )
    return result.returncode == 0, result.stderr


def valid_ops(ops):
    if not isinstance(ops, list):
        raise Stop(EXIT_REFUSED, "the operations are not a list")
    for o in ops:
        if not isinstance(o, dict) or o.get("op") not in ("put", "remove") or not isinstance(o.get("entry"), str) \
                or not ENTRY_RE.fullmatch(o["entry"]):
            raise Stop(EXIT_REFUSED, "an operation is not valid")
    if sum(1 for o in ops if o["op"] == "put") > 1:
        raise Stop(EXIT_REFUSED, "more than one put")
    return ops


def build_tree(repo, sha, tree, ops, source):
    """Fills the empty directory `tree` with the state `sha`, applies the operations and adds the index."""
    tree = Path(tree)
    if sha is not None:
        index = tree.parent / "index-file"
        env = dict(os.environ, GIT_INDEX_FILE=str(index))
        git(repo, "read-tree", sha, env=env)
        git_in_tree(repo, tree, "checkout-index", "-a", "-f", env=env)
        index.unlink()
    for o in ops:
        target = tree / o["entry"]
        if o["op"] == "remove":
            shutil.rmtree(target, ignore_errors=True)
        else:
            if o["entry"].startswith("release/") and target.exists():
                raise Stop(EXIT_EXISTS, "a release page exists already and is never replaced")
            shutil.rmtree(target, ignore_errors=True)
            target.parent.mkdir(parents=True, exist_ok=True)
            for path in Path(source).rglob("*"):
                if path.is_symlink():
                    raise Stop(EXIT_REFUSED, "the page has a link")
            shutil.copytree(source, target, symlinks=False)
    for group in ("pr", "release"):  # an empty group folder is not kept
        base = tree / group
        if base.is_dir() and not any(base.iterdir()):
            base.rmdir()
    (tree / ".nojekyll").write_text("", encoding="utf-8")
    (tree / "index.html").write_text(pages_index.render(entries_of_tree(tree)), encoding="utf-8")


def full_message(limit, sizes, total):
    lines = [f"The site is full. Limit: {limit} MiB."]
    lines += [f"{entry}: {n} bytes" for entry, n in sorted(sizes.items())]
    lines.append(f"total: {total} bytes")
    return "\n".join(lines) + "\n"


def publish(repo, remote, ops, source, limit=DEFAULT_LIMIT_MB, message_out=None, tries=TRIES, _before_push=None,
            _before_write_tree=None):
    """Applies the operations to gh-pages as one orphan commit. Returns the commit. Raises Stop."""
    ops = valid_ops(ops)
    if not ops:
        return None
    if any(o["op"] == "put" for o in ops) and source is None:
        raise Stop(EXIT_REFUSED, "a put needs a page")
    if any(o["op"] == "put" for o in ops):
        root = Path(source)
        for path in root.rglob("*"):
            if has_control_part(path.relative_to(root).parts):
                raise Stop(EXIT_REFUSED, "the page has a git control file")
    env = identity_env()
    for attempt in range(tries):
        old = remote_state(repo, remote)
        with tempfile.TemporaryDirectory(prefix="pages-") as scratch:
            tree = Path(scratch) / "tree"
            tree.mkdir()
            build_tree(repo, old, tree, ops, source)
            sizes, total = tree_sizes(tree)
            if any(o["op"] == "put" for o in ops) and total > limit * 1024 * 1024:
                if message_out:
                    Path(message_out).write_text(full_message(limit, sizes, total), encoding="utf-8")
                raise Stop(EXIT_FULL, "the site is full")
            index = Path(scratch) / "index-file"
            genv = dict(env, GIT_INDEX_FILE=str(index))
            git_in_tree(repo, tree, "add", "-A", "-f", ".", env=genv)
            if _before_write_tree is not None:
                _before_write_tree(repo, tree, genv)
            tree_id = git(repo, "write-tree", env=genv).stdout.strip()
            check_tree_modes(git(repo, "ls-tree", "-r", "-z", tree_id).stdout)
            summary = "Publish pages\n\n" + "\n".join(f"{o['op']} {o['entry']}" for o in ops) + "\n"
            commit = git(repo, "commit-tree", tree_id, "-m", summary, env=genv).stdout.strip()
        if _before_push is not None:
            _before_push(attempt)
        lease = f"--force-with-lease={BRANCH}:{old or ''}"
        pushed = git(repo, "push", "--porcelain", lease, remote, f"{commit}:refs/heads/{BRANCH}", check=False)
        if pushed.returncode == 0:
            return commit
    raise Stop(EXIT_RACE, "the push lost the race too often")


def cmd_apply(args):
    ops = valid_ops(json.loads(Path(args.ops).read_text(encoding="utf-8")))
    if not ops:
        print("no operation")
        return 0
    limit = limit_mb(os.environ.get("PAGES_SIZE_LIMIT_MB"))
    with tempfile.TemporaryDirectory(prefix="pages-site-") as scratch:
        source = None
        if any(o["op"] == "put" for o in ops):
            if not args.archive or not Path(args.archive).is_file():
                raise Stop(EXIT_REFUSED, "a put needs the archive of the page")
            source = Path(scratch) / "page"
            safe_unpack(args.archive, source)
            ok, report = check_page(source)
            if not ok:
                sys.stderr.write(report)
                raise Stop(EXIT_CHECK, "the check of the built page failed: nothing is published")
        commit = publish(args.repo, args.remote, ops, source, limit, args.message_out)
    print(f"published {commit}")
    return 0


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("entries", "apply"):
        p = sub.add_parser(name)
        p.add_argument("--repo", default=".")
        p.add_argument("--remote", default="origin")
        if name == "entries":
            p.add_argument("--out", required=True)
        else:
            p.add_argument("--ops", required=True)
            p.add_argument("--archive")
            p.add_argument("--message-out")
    p = sub.add_parser("unpack")
    p.add_argument("archive")
    p.add_argument("dest")
    args = ap.parse_args(argv[1:])
    try:
        if args.cmd == "entries":
            Path(args.out).write_text(json.dumps(entries_on_remote(args.repo, args.remote)), encoding="utf-8")
            return 0
        if args.cmd == "unpack":
            safe_unpack(args.archive, args.dest)
            return 0
        return cmd_apply(args)
    except Stop as stop:
        print(f"error: {stop}", file=sys.stderr)
        return stop.code


if __name__ == "__main__":
    sys.exit(main(sys.argv))
