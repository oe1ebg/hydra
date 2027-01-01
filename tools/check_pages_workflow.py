#!/usr/bin/env python3
"""Checks the structure of the Pages workflow (capability product-web, H14).

The file is `.github/workflows/pages.yml`. The check reads the text with the Python standard library only.
It fails on an action that is not pinned to a full commit SHA, on any use of a secret or a token, on a REST API call,
on permissions beyond the two jobs' own, on a deploy job without the environment github-pages or without the
push-to-main condition, and on an action that is not at the SHA that the owner gave.

Usage: check_pages_workflow.py [--file FILE]
"""
import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILE = ROOT / ".github" / "workflows" / "pages.yml"

SHA_RE = re.compile(r"^[0-9a-f]{40}$")
# The actions that the workflow must use, with the full SHA and the tag (as a comment) that the owner gave.
REQUIRED = {
    "actions/configure-pages": ("45bfe0192ca1faeb007ade9deae92b16b8254a0d", "v6.0.0"),
    "actions/upload-pages-artifact": ("184611a949513b20f61dfa428290541c8711cfdf", "v5.0.1"),
    "actions/deploy-pages": ("368f82528645a54fb793d4d04e342629a3f51346", "v5.0.1"),
    "actions/setup-node": ("8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce", "v7.2.0"),
}
CHECKOUT = ("actions/checkout", "d23441a48e516b6c34aea4fa41551a30e30af803")  # the SHA that release.yml uses
PERMISSIONS = {"build": {"contents": "read"}, "deploy": {"pages": "write", "id-token": "write"}}
USES_RE = re.compile(r"^\s*(?:-\s+)?uses:\s*(\S+?)@(\S+?)(?:\s+#\s*(.*?))?\s*$")
FORBIDDEN = [
    (re.compile(r"\bsecrets\b"), "the workflow uses secrets"),
    (re.compile(r"github\.token|\bGITHUB_TOKEN\b|\bGH_TOKEN\b"), "the workflow uses a token"),
    (re.compile(r"\bgh\s+api\b|api\.github\.com|\bcurl\b|\bwget\b"), "a step calls an API"),
    (re.compile(r"/dev/(tty|cu)"), "a step opens a device"),
]


def strip_comment(line):
    return re.sub(r"\s+#.*$", "", line).rstrip() if not line.lstrip().startswith("#") else ""


def jobs_of(lines):
    """Maps each job name to its lines (from the block `jobs:`)."""
    jobs, name, in_jobs = {}, None, False
    for line in lines:
        if re.match(r"^jobs:\s*$", line):
            in_jobs = True
            continue
        if in_jobs and re.match(r"^\S", line):
            in_jobs = False
        if not in_jobs:
            continue
        m = re.match(r"^  ([A-Za-z0-9_-]+):\s*$", line)
        if m:
            name = m.group(1)
            jobs[name] = []
        elif name is not None:
            jobs[name].append(line)
    return jobs


def permissions_of(lines):
    """The permissions of a job: a map, or None when it has no block at the job level."""
    for i, line in enumerate(lines):
        if re.match(r"^    permissions:\s*$", line):
            out = {}
            for nxt in lines[i + 1 :]:
                m = re.match(r"^      ([a-z-]+):\s*(\S+)\s*$", nxt)
                if not m:
                    break
                out[m.group(1)] = m.group(2)
            return out
        if re.match(r"^    permissions:\s*\S", line):
            return {"?": line.strip()}
    return None


def problems_of(text):
    problems = []
    raw = text.splitlines()
    lines = [strip_comment(l) for l in raw]
    code = "\n".join(lines)
    for rx, why in FORBIDDEN:
        if rx.search(code):
            problems.append(why)
    # every action: a full SHA; the required ones at the given SHA with the tag as a comment
    seen = {}
    for line in raw:
        m = USES_RE.match(line)
        if not m:
            continue
        action, ref, tag = m.group(1), m.group(2), m.group(3)
        seen[action] = (ref, tag)
        if not SHA_RE.match(ref):
            problems.append(f"{action} is not pinned to a full commit SHA: {ref}")
    for action, (sha, tag) in REQUIRED.items():
        if action not in seen:
            problems.append(f"the workflow does not use {action}")
            continue
        ref, found = seen[action]
        if ref != sha:
            problems.append(f"{action} is not at the given SHA {sha}")
        if found is None or found.split()[0] != tag:
            problems.append(f"{action} has no tag comment {tag}")
    if CHECKOUT[0] in seen and seen[CHECKOUT[0]][0] != CHECKOUT[1]:
        problems.append(f"{CHECKOUT[0]} is not at the SHA of release.yml")
    # no permissions at the top level
    top = [l for l in lines if re.match(r"^permissions:", l)]
    if top and any(l.strip() != "permissions: {}" for l in top):
        problems.append("the top level has permissions")
    jobs = jobs_of(lines)
    for name, want in PERMISSIONS.items():
        if name not in jobs:
            problems.append(f"the workflow has no job {name}")
            continue
        got = permissions_of(jobs[name])
        if got != want:
            problems.append(f"job {name} must have exactly the permissions {want}, found {got}")
    if "deploy" in jobs:
        body = "\n".join(jobs["deploy"])
        if not re.search(r"^    environment:\s*github-pages\s*$", body, re.M) and not re.search(
            r"^    environment:\s*\n      name:\s*github-pages\s*$", body, re.M
        ):
            problems.append("job deploy has not the environment github-pages")
        cond = re.search(r"^    if:\s*(.+)$", body, re.M)
        want = ("github.event_name == 'push'", "github.ref == 'refs/heads/main'")
        if not cond or not all(w in cond.group(1) for w in want):
            problems.append("job deploy does not run only on a push to main")
    if "build" in jobs and "environment:" in "\n".join(jobs["build"]):
        problems.append("job build has an environment")
    # the trigger: a push to main and nothing else
    on = re.search(r"^on:\s*\n((?:[ ]+.*\n?)+)", "\n".join(lines) + "\n", re.M)
    if not on or re.findall(r"^  ([a-z_]+):", on.group(1), re.M) != ["push"] or not re.search(r"^\s+- main\s*$", on.group(1), re.M):
        problems.append("the workflow must run on a push to main only")
    # Node 26 or newer, and the pinned tools in run steps
    nodes = re.findall(r"node-version:\s*['\"]?(\d+)", code)
    if not nodes or any(int(n) < 26 for n in nodes):
        problems.append("the workflow must set Node 26 or newer")
    if not re.search(r"pnpm@12\.15\.0\b", code):
        problems.append("the workflow does not install pnpm 12.15.0")
    if not re.search(r"wasm-pack\b.*--version 0\.15\.0\b", code):
        problems.append("the workflow does not install wasm-pack 0.15.0")
    return problems


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--file", default=str(FILE))
    args = ap.parse_args(argv[1:])
    path = Path(args.file)
    if not path.is_file():
        print(f"error: {path} does not exist", file=sys.stderr)
        return 1
    problems = problems_of(path.read_text(encoding="utf-8"))
    for p in problems:
        print(f"error: {p}", file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
