#!/usr/bin/env python3
"""Checks the JSON plan of dist: the archives and the installers must be exactly the expected ones.

Usage: dist plan [--tag TAG] --output-format=json | check_dist_plan.py [--tag TAG]
With --tag, the plan must also be for that tag.
"""
import argparse
import json
import sys

TARGETS = [
    "aarch64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu",
]
ARCHIVES = sorted(f"hydra-{t}.tar.xz" for t in TARGETS)
INSTALLERS = ["hydra-radio.rb"]
RULE_FILE = "70-hydra.rules"
NOTICES_FILE = "THIRD-PARTY-NOTICES.txt"


def compare(what, found, expected):
    if found == expected:
        return None
    missing = [x for x in expected if x not in found]
    extra = [x for x in found if x not in expected]
    return f"{what} differ: missing {missing}, extra {extra}"


def check_plan(plan, tag=None):
    """Returns the list of differences. An empty list means that the plan is right."""
    if not isinstance(plan, dict):
        return ["the plan is not a JSON object"]
    artifacts = plan.get("artifacts")
    if not isinstance(artifacts, dict) or not artifacts:
        return ["the plan has no artifacts"]
    errors = []
    kinds = {name: (info.get("kind") if isinstance(info, dict) else None) for name, info in artifacts.items()}
    archives = sorted(n for n, k in kinds.items() if k == "executable-zip")
    installers = sorted(n for n, k in kinds.items() if k == "installer")
    for what, found, expected in (("executable archives", archives, ARCHIVES), ("installers", installers, INSTALLERS)):
        diff = compare(what, found, expected)
        if diff:
            errors.append(diff)
    for name in archives:
        info = artifacts[name]
        assets = info.get("assets")
        assets = assets if isinstance(assets, list) else []
        names = {a.get("name") for a in assets if isinstance(a, dict)}
        if RULE_FILE not in names:
            errors.append(f"the archive {name} does not list the rule file {RULE_FILE} as an asset")
        if NOTICES_FILE not in names:
            errors.append(f"the archive {name} does not list the notices file {NOTICES_FILE} as an asset")
    if tag is not None and plan.get("announcement_tag") != tag:
        errors.append(f"the plan is for the tag {plan.get('announcement_tag')!r}, not for {tag!r}")
    return errors


def main(argv=None, stdin=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--tag", help="the tag that the plan must be for")
    args = ap.parse_args(argv)
    raw = (stdin or sys.stdin).read()
    try:
        plan = json.loads(raw)
    except ValueError as e:
        print(f"dist plan: the output is not valid JSON: {e}", file=sys.stderr)
        return 1
    errors = check_plan(plan, args.tag)
    for e in errors:
        print(f"dist plan: {e}", file=sys.stderr)
    if errors:
        return 1
    print("dist plan: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
