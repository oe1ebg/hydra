#!/usr/bin/env python3
"""Plans the operations of one Pages run (capability product-web, H14.26 to H14.33).

An operation is {"op": "put" | "remove", "entry": "main" | "pr/N" | "release/TAG"}: it names exactly one entry.
The event comes through the environment (PAGES_EVENT, PAGES_ACTION, PAGES_PR, PAGES_MERGED, PAGES_TAG,
PAGES_RUN_EVENT, PAGES_RUN_CONCLUSION, PAGES_BUILT) and JSON data files. No text of a pull request, a tag or a release
reaches a command line. A refused input gives exit code 2 and no output file.

Usage: pages_plan.py [--existing FILE] [--open-prs FILE] [--releases FILE] --out FILE
  --existing   JSON list of the entries of the site
  --open-prs   JSON list of the open pull requests: numbers, or objects with "number"
  --releases   JSON list of releases: objects with "tag_name" (or "tag"), "draft" and "published_at"
"""
import argparse
import json
import os
import re
import sys

KEEP_RELEASES = 3
PR_RE = re.compile(r"[1-9][0-9]*")
# the version-tag pattern of the Release workflow: v, three dot-separated numbers, an optional suffix
TAG_RE = re.compile(r"v[0-9]+\.[0-9]+\.[0-9]+[A-Za-z0-9.+-]*")
ENTRY_RE = re.compile(r"main|pr/[1-9][0-9]*|release/v[0-9]+\.[0-9]+\.[0-9]+[A-Za-z0-9.+-]*")


class Refused(Exception):
    """An input that the plan refuses."""


def pr_number(value):
    """The number of a pull request as text. Refuses everything but a positive decimal integer."""
    text = str(value) if isinstance(value, int) and not isinstance(value, bool) else value
    if not isinstance(text, str) or not PR_RE.fullmatch(text):
        raise Refused("the pull request number is not a positive decimal integer")
    return text


def tag_name(value):
    if not isinstance(value, str) or not TAG_RE.fullmatch(value):
        raise Refused("the tag does not match the version-tag pattern")
    return value


def op(kind, entry):
    if not ENTRY_RE.fullmatch(entry):
        raise Refused("the entry name is not valid")
    return {"op": kind, "entry": entry}


def published(releases):
    """The published, non-draft releases with a valid tag, newest first (by publish time, then by tag)."""
    rows = []
    for r in releases or []:
        tag = r.get("tag_name", r.get("tag"))
        if r.get("draft") or not isinstance(tag, str) or not TAG_RE.fullmatch(tag) or not r.get("published_at"):
            continue
        rows.append((str(r["published_at"]), tag))
    rows.sort(reverse=True)
    return [tag for _, tag in rows]


def newest(releases):
    return published(releases)[:KEEP_RELEASES]


def release_ops(tag, releases, existing):
    """A put of release/TAG when the tag is among the newest three and has no page, and a remove of every other page."""
    keep = newest(releases)
    ops = []
    if tag is not None and tag in keep and f"release/{tag}" not in existing:
        ops.append(op("put", f"release/{tag}"))
    ops += prune_ops(keep, existing)
    return ops


def prune_ops(keep, existing):
    ops = []
    for entry in sorted(existing):
        if entry.startswith("release/") and ENTRY_RE.fullmatch(entry) and entry[len("release/") :] not in keep:
            ops.append(op("remove", entry))
    return ops


def plan(event, action="", pr="", merged=False, tag="", open_prs=None, releases=None, existing=None,
         run_event="", run_conclusion="", built=True):
    """The list of operations of one run. Raises Refused for an input that is not valid."""
    existing = set(existing or [])
    ops = []
    if event == "pull_request":
        n = pr_number(pr)
        if action in ("opened", "reopened", "synchronize"):
            ops.append(op("put", f"pr/{n}"))
        elif action == "closed":  # a close and a merge both remove the preview
            ops.append(op("remove", f"pr/{n}"))
    elif event == "push":
        ops.append(op("put", "main"))
    elif event == "release":
        t = tag_name(tag)
        if action == "deleted":
            ops.append(op("remove", f"release/{t}"))
            ops += prune_ops(newest(releases), existing - {f"release/{t}"})
        elif action in ("published", "edited"):
            ops += release_ops(t, releases, existing)
    elif event == "workflow_run":
        t = tag_name(tag)
        if run_event == "push" and run_conclusion == "success":
            ops += release_ops(t, releases, existing)
    elif event in ("schedule", "workflow_dispatch"):
        open_numbers = {pr_number(p.get("number") if isinstance(p, dict) else p) for p in (open_prs or [])}
        for entry in sorted(existing):
            if re.fullmatch(r"pr/[1-9][0-9]*", entry) and entry[3:] not in open_numbers:
                ops.append(op("remove", entry))
        ops += prune_ops(newest(releases), existing)
    if not built:
        ops = [o for o in ops if o["op"] != "put"]
    return ops


def read_json(path):
    if not path:
        return []
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--existing")
    ap.add_argument("--open-prs")
    ap.add_argument("--releases")
    ap.add_argument("--out", required=True)
    args = ap.parse_args(argv[1:])
    env = os.environ.get
    try:
        ops = plan(
            env("PAGES_EVENT", ""),
            env("PAGES_ACTION", ""),
            env("PAGES_PR", ""),
            env("PAGES_MERGED", "") == "true",
            env("PAGES_TAG", ""),
            read_json(args.open_prs),
            read_json(args.releases),
            read_json(args.existing),
            env("PAGES_RUN_EVENT", ""),
            env("PAGES_RUN_CONCLUSION", ""),
            env("PAGES_BUILT", "yes") == "yes",
        )
    except Refused as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    with open(args.out, "w", encoding="utf-8") as handle:
        json.dump(ops, handle)
    for o in ops:
        print(f"{o['op']} {o['entry']}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
