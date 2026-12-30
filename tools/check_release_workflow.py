#!/usr/bin/env python3
"""Checks the structure of the release workflow files and of the dist configuration.

The files are `release.yml` (the build, on version tags) and `formula.yml` (the formula job, on release
published). They are read from `.github/workflows/`, or from `release-staging/` while they are staged there.
The check reads the text with the Python standard library only: it needs no YAML package.

Usage: check_release_workflow.py [--root DIR] [--workflows DIR]
"""
import argparse
import re
import sys
from pathlib import Path

SHA_RE = re.compile(r"^[0-9a-f]{40}$")
VERSION_TAG_RE = re.compile(r"^'?\"?(v?)\[0-9\]\+\.\[0-9\]\+\.\[0-9\]\+")
TARGETS = [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu",
]
FORBIDDEN = [
    (r"gh\s+release\s+(edit|delete)", "a step edits or deletes a release"),
    (r"--draft=false", "a step undrafts a release"),
    (r"\bgit\s+(tag|push)\b", "a step runs `git tag` or `git push`"),
    (r"\bdist\s+host\b", "a step runs `dist host`, which publishes the release"),
    (r"/dev/(tty|cu)", "a step opens a device"),
]


def strip_comment(line):
    """Drops a `#` comment. A `#` inside a quoted value is not used in these files."""
    out = []
    quote = None
    for ch in line:
        if quote:
            if ch == quote:
                quote = None
        elif ch in "'\"":
            quote = ch
        elif ch == "#":
            break
        out.append(ch)
    return "".join(out).rstrip()


def code_lines(text):
    return [strip_comment(line) for line in text.splitlines()]


def indent_of(line):
    return len(line) - len(line.lstrip(" "))


def top_blocks(lines):
    """Maps each top-level key to its list of lines."""
    blocks = {}
    key = None
    for line in lines:
        if not line.strip():
            continue
        if indent_of(line) == 0:
            m = re.match(r"^([A-Za-z0-9_\"'-]+):", line)
            key = m.group(1).strip("\"'") if m else None
            blocks.setdefault(key, []).append(line)
        elif key is not None:
            blocks[key].append(line)
    return blocks


def split_jobs(block):
    """Maps each job name to its lines. `block` is the `jobs:` block."""
    jobs = {}
    name = None
    for line in block[1:]:
        if not line.strip():
            continue
        m = re.match(r"^  ([A-Za-z0-9_-]+):\s*$", line)
        if m:
            name = m.group(1)
            jobs[name] = []
        elif name is not None:
            jobs[name].append(line)
    return jobs


def job_needs(lines):
    needs = []
    for i, line in enumerate(lines):
        m = re.match(r"^    needs:\s*(.*)$", line)
        if not m:
            continue
        rest = m.group(1).strip()
        if rest:
            needs += re.findall(r"[A-Za-z0-9_-]+", rest.strip("[]"))
        else:
            for nxt in lines[i + 1:]:
                mm = re.match(r"^\s+-\s*([A-Za-z0-9_-]+)\s*$", nxt)
                if not mm:
                    break
                needs.append(mm.group(1))
    return needs


def needs_gate(name, jobs, seen=None):
    seen = seen or set()
    if name in seen:
        return False
    seen.add(name)
    needs = job_needs(jobs[name])
    if "gate" in needs:
        return True
    return any(n in jobs and needs_gate(n, jobs, seen) for n in needs)


def check_triggers(fname, blocks, errors, expect):
    on = blocks.get("on") or blocks.get("true") or []
    if not on:
        errors.append(f"{fname}: no `on:` block")
        return
    body = [l for l in on[1:] if l.strip()]
    events = [l.strip().rstrip(":") for l in body if indent_of(l) == 2 and l.strip().endswith(":")]
    events += [l.strip().split(":")[0] for l in body if indent_of(l) == 2 and not l.strip().endswith(":")]
    text = "\n".join(on)
    for bad in ("pull_request", "pull_request_target", "schedule", "workflow_dispatch", "workflow_run"):
        if bad in events or re.search(rf"\b{bad}\b", text):
            errors.append(f"{fname}: trigger `{bad}` is not allowed")
    if expect == "tags":
        if events != ["push"]:
            errors.append(f"{fname}: the only trigger must be `push` of version tags, found {events}")
        if re.search(r"^\s+branches(-ignore)?:", text, re.M):
            errors.append(f"{fname}: a branch trigger is not allowed")
        if not re.search(r"^\s+tags:", text, re.M):
            errors.append(f"{fname}: the push trigger has no `tags:`")
        patterns = [l.strip()[1:].strip() for l in body if re.match(r"^\s{6,}-\s", l)]
        if not patterns:
            errors.append(f"{fname}: the push trigger lists no tag pattern")
        for pat in patterns:
            if not VERSION_TAG_RE.match(pat):
                errors.append(f"{fname}: tag pattern {pat} is not a version pattern")
    else:
        if events != ["release"]:
            errors.append(f"{fname}: the only trigger must be `release`, found {events}")
        types = re.findall(r"types:\s*\[(.*?)\]", text)
        if types != ["published"]:
            errors.append(f"{fname}: the release trigger must have `types: [published]`")


def check_uses(fname, lines, errors):
    for line in lines:
        m = re.match(r"^\s*(?:-\s*)?uses:\s*(\S+)\s*$", line)
        if not m:
            continue
        ref = m.group(1).strip("'\"")
        if ref.startswith("./"):
            continue
        sha = ref.split("@", 1)[1] if "@" in ref else ""
        if not SHA_RE.match(sha):
            errors.append(f"{fname}: `uses: {ref}` is not pinned to a full 40-character commit SHA")


def check_permissions(fname, blocks, jobs, errors):
    if "permissions" in blocks:
        errors.append(f"{fname}: permissions at the top level are not allowed")
    for name, lines in jobs.items():
        for line in lines:
            m = re.match(r"^\s+[\"']?(contents|id-token|attestations|[a-z-]+)[\"']?:\s*[\"']?write[\"']?\s*$", line)
            if re.search(r"write-all", line):
                errors.append(f"{fname}: job {name} has write-all")
            if not m:
                continue
            perm = m.group(1)
            if perm == "contents" and name not in ("draft-release", "upload"):
                errors.append(f"{fname}: contents: write in job {name}; only draft-release or upload may have it")
            elif perm in ("id-token", "attestations") and name != "attest":
                errors.append(f"{fname}: {perm}: write in job {name}; only attest may have it")
            elif perm not in ("contents", "id-token", "attestations"):
                errors.append(f"{fname}: {perm}: write in job {name} is not allowed")


def check_release(fname, text, lines, blocks, jobs, errors):
    for need in ("gate", "draft-release", "attest"):
        if need not in jobs:
            errors.append(f"{fname}: the job `{need}` is missing")
    if "gate" in jobs:
        for name in jobs:
            if name != "gate" and not needs_gate(name, jobs):
                errors.append(f"{fname}: job {name} does not need the gate job")
    joined = re.sub(r"\\\n\s*", " ", "\n".join(lines))
    create = [l for l in joined.splitlines() if re.search(r"gh\s+release\s+create", l)]
    if not create:
        errors.append(f"{fname}: no `gh release create` step")
    for l in create:
        if "--draft" not in l or "--verify-tag" not in l:
            errors.append(f"{fname}: `gh release create` needs --draft and --verify-tag")
    if "draft-release" in jobs:
        if not any("gh release create" in l for l in jobs["draft-release"]):
            errors.append(f"{fname}: `gh release create` is not in the draft-release job")
    if "attest" in jobs:
        if not any(re.search(r"uses:\s*actions/attest@", l) for l in jobs["attest"]):
            errors.append(f"{fname}: the attest job has no attestation step")
        if not any("GITHUB_STEP_SUMMARY" in l for l in jobs["attest"]):
            errors.append(f"{fname}: the attest job writes no skip note to the job summary")
    if "SHA256SUMS" not in text:
        errors.append(f"{fname}: the combined checksum file name SHA256SUMS is missing")
    if not re.search(r"sha256sum -c SHA256SUMS", text):
        errors.append(f"{fname}: SHA256SUMS is not checked with `sha256sum -c`")
    gate = "\n".join(jobs.get("gate", []))
    if "tools/ci.sh" not in gate:
        errors.append(f"{fname}: the gate does not run tools/ci.sh")
    if "verify-release-tag.sh" not in gate:
        errors.append(f"{fname}: the gate does not verify the tag signature")
    if "dist generate" not in gate:
        errors.append(f"{fname}: the gate does not check the dist configuration")
    for t in TARGETS:
        if not re.search(rf"target:\s*{re.escape(t)}\b", text):
            errors.append(f"{fname}: the build matrix has no target {t}")
    m = re.search(r"target:\s*aarch64-unknown-linux-gnu,\s*runner:\s*(\S+?)\s*}", text)
    if not m or not m.group(1).endswith("-arm"):
        errors.append(f"{fname}: aarch64-unknown-linux-gnu needs a native ARM Linux runner (label ending in -arm)")
    if "HOMEBREW_TAP_TOKEN" in text:
        errors.append(f"{fname}: only the formula workflow may read the tap secret")


def check_formula(fname, text, jobs, errors):
    if len(jobs) != 1:
        errors.append(f"{fname}: expected one job, found {sorted(jobs)}")
    if any(job_needs(l) for l in jobs.values()):
        errors.append(f"{fname}: the formula job must not need another job")
    if "HOMEBREW_TAP_TOKEN" not in text:
        errors.append(f"{fname}: the tap secret HOMEBREW_TAP_TOKEN is not used")
    if "hydra.rb" not in text:
        errors.append(f"{fname}: the formula asset is not checked")
    if not re.search(r"is not a version tag", text):
        errors.append(f"{fname}: no stop with a reason for a tag that is not a version tag")
    if not re.search(r"::error::.*HOMEBREW_TAP_TOKEN.*owner creates", text):
        errors.append(f"{fname}: the missing-secret message must name the secret and say that the owner creates it")


def check_workflow_file(path, kind, errors):
    fname = path.name
    text = path.read_text()
    lines = code_lines(text)
    blocks = top_blocks(lines)
    jobs = split_jobs(blocks.get("jobs", []))
    if not jobs:
        errors.append(f"{fname}: no jobs")
        return
    check_triggers(fname, blocks, errors, "tags" if kind == "release" else "release")
    check_uses(fname, lines, errors)
    check_permissions(fname, blocks, jobs, errors)
    for pat, why in FORBIDDEN:
        if re.search(pat, "\n".join(lines)):
            errors.append(f"{fname}: {why}")
    if kind == "release":
        check_release(fname, text, lines, blocks, jobs, errors)
    else:
        check_formula(fname, text, jobs, errors)


def check_dist_config(root, errors):
    path = root / "dist-workspace.toml"
    if not path.is_file():
        errors.append("dist-workspace.toml is missing")
        return None
    text = path.read_text()
    m = re.search(r'^cargo-dist-version\s*=\s*"(\d+\.\d+\.\d+)"', text, re.M)
    if not m:
        errors.append("dist-workspace.toml: cargo-dist-version must be one fixed version")
    targets = re.search(r"^targets\s*=\s*\[(.*?)\]", text, re.M | re.S)
    found = re.findall(r'"([^"]+)"', targets.group(1)) if targets else []
    if sorted(found) != sorted(TARGETS):
        errors.append(f"dist-workspace.toml: targets must be exactly {TARGETS}, found {found}")
    inst = re.search(r"^installers\s*=\s*\[(.*?)\]", text, re.M | re.S)
    if not inst or re.findall(r'"([^"]+)"', inst.group(1)) != ["homebrew"]:
        errors.append('dist-workspace.toml: installers must be exactly ["homebrew"]')
    if not re.search(r'^checksum\s*=\s*"sha256"', text, re.M):
        errors.append('dist-workspace.toml: checksum must be "sha256"')
    if not re.search(r"^github-attestations\s*=\s*true", text, re.M):
        errors.append("dist-workspace.toml: github-attestations must be true")
    if not re.search(r'^allow-dirty\s*=\s*\[[^\]]*"ci"', text, re.M):
        errors.append('dist-workspace.toml: allow-dirty must list "ci" (release.yml is hand-edited)')
    commits = re.search(r"^github-action-commits\s*=\s*\{(.*?)\}", text, re.M | re.S)
    if not commits:
        errors.append("dist-workspace.toml: github-action-commits is missing")
    else:
        pairs = re.findall(r'"([^"]+)"\s*=\s*"([^"]*)"', commits.group(1))
        if not pairs:
            errors.append("dist-workspace.toml: github-action-commits names no action")
        for action, sha in pairs:
            if not SHA_RE.match(sha):
                errors.append(f"dist-workspace.toml: {action} is not a full 40-character commit SHA")
    return m.group(1) if m else None


def find_workflows(root, workflows):
    if workflows:
        return Path(workflows)
    live = root / ".github" / "workflows"
    if live.is_dir() and any(live.glob("*.yml")):
        return live
    return root / "release-staging"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--root", default=str(Path(__file__).resolve().parent.parent))
    ap.add_argument("--workflows", help="the folder of the workflow files")
    args = ap.parse_args(argv)
    root = Path(args.root)
    errors = []
    version = check_dist_config(root, errors)
    folder = find_workflows(root, args.workflows)
    release = folder / "release.yml"
    formula = folder / "formula.yml"
    for path, kind in ((release, "release"), (formula, "formula")):
        if not path.is_file():
            errors.append(f"{path.name}: not found in {folder}")
        else:
            check_workflow_file(path, kind, errors)
    if release.is_file() and version:
        text = release.read_text()
        if f'DIST_VERSION: "{version}"' not in text:
            errors.append(f"release.yml: DIST_VERSION must be {version}, the version of dist-workspace.toml")
    if errors:
        for e in errors:
            print(f"release workflow: {e}", file=sys.stderr)
        return 1
    print(f"release workflow: ok ({folder.name})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
