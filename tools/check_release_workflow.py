#!/usr/bin/env python3
"""Checks the structure of the release workflow files and of the dist configuration.

The files are `release.yml` (the build, on version tags) and `formula.yml` (the formula job, on release
published). They are read from `.github/workflows/`.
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
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu",
]
RUNNERS = {
    "aarch64-apple-darwin": "macos-15",
    "aarch64-unknown-linux-gnu": "ubuntu-22.04-arm",
    "x86_64-unknown-linux-gnu": "ubuntu-22.04",
}
# The permissions of each job: exactly these, nothing beyond.
PERMISSIONS = {
    "release": {
        "gate": {"contents": "read"},
        "build": {"contents": "read"},
        "attest": {"contents": "read", "id-token": "write", "attestations": "write"},
        "formula-build": {"contents": "read"},
        "draft-release": {"contents": "write"},
    },
    "formula": {"formula": {"contents": "read"}},
}
# A word before a command: the start of a line, or a shell separator.
_START = r"(?:^|(?<=[\s;&|(`$]))"
GH_OPTS = r"(?:\s+-\S+(?:\s+[^\s-]\S*)?)*"
GIT_OPTS = r"(?:\s+(?:-[Cc]\s+\S+|-\S+))*"
GH_PUBLISH_RE = re.compile(_START + r"gh" + GH_OPTS + r"\s+(?:api\b|release\s+(?:edit|delete)\b)", re.M)
GIT_WRITE_RE = re.compile(_START + r"(?:\S*/)?git" + GIT_OPTS + r"\s+(?:push|tag)\b", re.M)
FORBIDDEN = [
    (r"--draft=false", "a step undrafts a release"),
    (r"(?<![\w.-])dist\s+host\b", "a step runs `dist host`, which publishes the release"),
    (r"(?<![\w.-])dist\s+generate\b", "a step runs `dist generate`"),
    (r"/dev/(tty|cu)", "a step opens a device"),
]
CI_RE = r"(?:\./)?tools/ci\.sh"
VERIFY_RE = r'\.github/scripts/verify-release-tag\.sh "\$TAG"(?: \.github/allowed_signers)?'
PLAN_RE = (r'set -euo pipefail\n'
           r'dist plan --tag "\$TAG" --output-format=json \| python3 tools/check_dist_plan\.py --tag "\$TAG"')
DENY_RE = r"cargo deny(?: --locked)? check"
DENY_PIN_RE = re.compile(r'^DENY_VERSION="(\d+\.\d+\.\d+)"\s*$', re.M)
DENY_INSTALL_RE = re.compile(r"cargo install\b[^\n]*\bcargo-deny\b[^\n]*")
PROFILE_RE = r"cargo build --profile dist --locked"
DEFAULT_REF_RE = r"^\s+DEFAULT_REF:\s*refs/remotes/origin/\$\{\{\s*github\.event\.repository\.default_branch\s*\}\}\s*$"
ASSET_QUERY_RE = re.compile(
    r'^\s*[A-Za-z_][A-Za-z0-9_]*="\$\(gh release view [^)]*\)"\s*\|\|\s*'
    r'\{\s*echo "::error::[^"]*";\s*exit 1;?\s*\}\s*$')
THREE_LINES = 'test "$(wc -l < SHA256SUMS)" -eq 3'
SHELL_RE = re.compile(r"(?:^|[\s{,])[\"']?shell[\"']?\s*:")
DEFAULTS_RE = re.compile(r"(?:^|[\s{,])[\"']?defaults[\"']?\s*:")
TOKEN_RE = re.compile(r"secrets\.|github\.token|\bGH_TOKEN\b|\bGITHUB_TOKEN\b")
DRAFT_FORBIDDEN_RE = re.compile(
    _START + r"(?:(?:\S*/)?dist(?![\w./-])|curl\b|wget\b|cargo\b|rustup\b)", re.M)
RUN_BLOCK_VALUES = ("|", "|-", "|+")
STEP_START_RE = re.compile(r"^      - [A-Za-z0-9_-]+:(?:\s|$)")
PRERELEASE_ENV_RE = r"^\s+PRERELEASE:\s*\$\{\{\s*github\.event\.release\.prerelease\s*\}\}\s*$"
PUSH_CONDITION_RE = r"steps\.check\.outputs\.go == 'true'"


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


def job_fields(lines):
    """Splits the lines of a job into its keys: {key: (inline value, block lines)}."""
    fields = {}
    key = None
    for line in lines:
        if not line.strip():
            continue
        if indent_of(line) == 4:
            m = re.match(r"^    ([A-Za-z0-9_-]+):\s*(.*)$", line)
            key = m.group(1) if m else None
            if m:
                fields[key] = (m.group(2).strip(), [])
        elif key is not None and indent_of(line) > 4:
            fields[key][1].append(line)
    return fields


def dedent(block):
    block = [l for l in block if l.strip()]
    if not block:
        return ""
    cut = min(indent_of(l) for l in block)
    return "\n".join(l[cut:].rstrip() for l in block)


def parse_steps(job_lines):
    """The steps of a job: a dict each with name, if, continue-on-error, uses, run, env, with and raw lines."""
    steps_block = job_fields(job_lines).get("steps", ("", []))[1]
    groups = []
    for line in steps_block:
        if re.match(r"^      - ", line):
            groups.append(["        " + line[8:]])
        elif groups:
            groups[-1].append(line)
    steps = []
    for raw in groups:
        step = {"name": None, "if": None, "continue-on-error": None, "uses": None, "run": None,
                "env": [], "with": [], "raw": raw}
        i = 0
        while i < len(raw):
            m = re.match(r"^        ([A-Za-z0-9_-]+):\s*(.*)$", raw[i])
            i += 1
            if not m:
                continue
            key, val = m.group(1), m.group(2).strip()
            block = []
            while i < len(raw) and (not raw[i].strip() or indent_of(raw[i]) > 8):
                block.append(raw[i])
                i += 1
            if key == "run":
                step["run"] = dedent(block) if val in ("|", "|-", "|+", ">", ">-") else val
            elif key in ("env", "with"):
                step[key] = block
            elif key in ("name", "if", "continue-on-error", "uses"):
                step[key] = val
        steps.append(step)
    return steps


def step_form_problems(job_lines):
    """Lists the step and run forms of a job that parse_steps does not read."""
    problems = []
    for line in job_lines:
        if line.strip() and indent_of(line) == 4 and not line.lstrip().startswith("#") \
                and not re.match(r"^    [A-Za-z0-9_-]+:(\s.*)?$", line):
            problems.append(f"the job line `{line.strip()[:50]}` is not in the form `key: value`")
    steps_val, block = job_fields(job_lines).get("steps", ("", []))
    if steps_val:
        problems.append("`steps:` is not a block list")
        return problems
    i = 0
    while i < len(block):
        line = block[i]
        i += 1
        ind = indent_of(line)
        if ind == 6:
            if not STEP_START_RE.match(line):
                problems.append(f"the step `{line.strip()[:50]}` is not in the form `- key: value`")
        elif ind < 8:
            problems.append(f"the line `{line.strip()[:50]}` is at an indent that the step reader does not use")
        elif ind == 8 and not re.match(r"^        ([A-Za-z0-9_-]+):\s*(.*)$", line):
            problems.append(f"the line `{line.strip()[:50]}` in a step is not in the form `key: value`")
        m = re.match(r"^(?:      - |        )run:\s*(.*)$", line)
        if m:
            val = m.group(1).strip()
            nested = []
            while i + len(nested) < len(block) and indent_of(block[i + len(nested)]) > 8:
                nested.append(block[i + len(nested)])
            if val[:1] in ("|", ">"):
                if val not in RUN_BLOCK_VALUES:
                    problems.append(f"the `run: {val}` form")
            elif not val or val[:1] in "&*!" or nested:
                problems.append("a `run:` value that is not one line or a `|` block")
            elif val[:1] in "'\"" and (len(val) < 2 or val[-1] != val[0]):
                problems.append("a quoted `run:` value that is not closed on its line")
    return problems


def check_forms(fname, jobs, errors):
    for name, lines in jobs.items():
        for problem in step_form_problems(lines):
            errors.append(f"{fname}: job {name}: the step or run form cannot be read: {problem}")


def check_keys(fname, lines, jobs, errors):
    """No `shell:` and no `defaults:` anywhere, and no `if:` on a job other than the gate (see check_gate)."""
    for line in lines:
        if SHELL_RE.search(line):
            errors.append(f"{fname}: `shell:` is not allowed (`{line.strip()[:50]}`)")
        if DEFAULTS_RE.search(line):
            errors.append(f"{fname}: `defaults:` is not allowed (`{line.strip()[:50]}`)")
    for name, job_lines in jobs.items():
        if name != "gate" and "if" in job_fields(job_lines):
            errors.append(f"{fname}: job {name} has `if:`, which can skip it")


def run_texts(jobs):
    return [(job, s["run"]) for job, lines in jobs.items() for s in parse_steps(lines) if s["run"] is not None]


def parse_permissions(inline, block):
    """Returns ({permission: level}, [scalar values]) of a job's permissions."""
    perms = {}
    scalars = []
    if inline.startswith("{"):
        perms.update(re.findall(r"[\"']?([\w-]+)[\"']?\s*:\s*[\"']?([\w-]+)[\"']?", inline))
    elif inline:
        scalars.append(inline.strip("\"'"))
    for line in block:
        m = re.match(r"^\s+[\"']?([\w-]+)[\"']?:\s*[\"']?([\w-]+)[\"']?\s*$", line)
        if m:
            perms[m.group(1)] = m.group(2)
    return perms, scalars


def check_permissions(fname, kind, blocks, jobs, errors):
    if "permissions" in blocks:
        errors.append(f"{fname}: permissions at the top level are not allowed")
    for name, lines in jobs.items():
        fields = job_fields(lines)
        if "permissions" not in fields:
            errors.append(f"{fname}: job {name} has no permissions list")
            continue
        perms, scalars = parse_permissions(*fields["permissions"])
        for value in scalars:
            errors.append(f"{fname}: permissions: {value} in job {name} is not allowed")
        allowed = PERMISSIONS[kind].get(name, {})
        for perm, level in perms.items():
            if allowed.get(perm) != level:
                errors.append(f"{fname}: {perm}: {level} in job {name} is not allowed (beyond its list {allowed})")
        for perm, level in allowed.items():
            if perms.get(perm) != level and not scalars:
                errors.append(f"{fname}: job {name} lacks {perm}: {level}")


def check_runs(fname, kind, jobs, errors):
    """The rules on the commands of every run step."""
    push_job_step = None
    if kind == "formula":
        push_job_step = push_step(jobs)
    for job, lines in jobs.items():
        for step in parse_steps(lines):
            run = step["run"]
            if run is None:
                continue
            if GH_PUBLISH_RE.search(run):
                errors.append(f"{fname}: a step runs `gh api` or edits or deletes a release")
            for pat, why in FORBIDDEN:
                if re.search(pat, run):
                    errors.append(f"{fname}: {why}")
            if re.search(r"notari[sz]|notarytool", run, re.I):
                errors.append(f"{fname}: a step notarises")
            if GIT_WRITE_RE.search(run):
                if kind == "release" or push_job_step is None or step["raw"] != push_job_step["raw"]:
                    errors.append(f"{fname}: a step runs `git tag` or `git push` outside the formula push step")
                elif re.search(_START + r"(?:\S*/)?git" + GIT_OPTS + r"\s+tag\b", run, re.M):
                    errors.append(f"{fname}: the formula push step runs `git tag`")


def push_step(jobs):
    """The formula step that has the tap token in its env."""
    for lines in jobs.values():
        for step in parse_steps(lines):
            if any("HOMEBREW_TAP_TOKEN" in l for l in step["env"]):
                return step
    return None


def check_text_rules(fname, text, errors):
    if re.search(r"macos-14", text):
        errors.append(f"{fname}: the runner label macos-14 is retired")
    if re.search(r"windows", text, re.I):
        errors.append(f"{fname}: a Windows target or runner is not allowed")
    if re.search(r"notari[sz]|notarytool", text, re.I):
        errors.append(f"{fname}: a notarisation step is not part of this release")


def find_step(fname, steps, pattern, missing, errors):
    """Finds the step whose whole run command matches. A step with `if:` or `continue-on-error` does not count."""
    found = [s for s in steps if s["run"] is not None and re.fullmatch(pattern, s["run"].strip())]
    if not found:
        errors.append(f"{fname}: {missing}")
        return None
    step = found[0]
    if step["if"] is not None:
        errors.append(f"{fname}: the gate step `{step['name'] or step['run']}` has `if:`, which can skip it")
    if step["continue-on-error"] not in (None, "false"):
        errors.append(f"{fname}: the gate step `{step['name'] or step['run']}` has `continue-on-error`")
    return step


def check_gate(fname, jobs, errors):
    if "gate" not in jobs:
        return
    fields = job_fields(jobs["gate"])
    if fields.get("continue-on-error", ("false", []))[0] not in ("false",):
        errors.append(f"{fname}: the gate job has `continue-on-error`")
    if "if" in fields:
        errors.append(f"{fname}: the gate job has `if:`, which can skip it")
    steps = parse_steps(jobs["gate"])
    find_step(fname, steps, CI_RE, "the gate does not run tools/ci.sh as a command whose result counts", errors)
    verify = find_step(fname, steps, VERIFY_RE,
                       "the gate does not verify the tag: the run command must be the call of "
                       ".github/scripts/verify-release-tag.sh with the tag alone", errors)
    if verify is not None and not any(re.match(DEFAULT_REF_RE, l) for l in verify["env"]):
        errors.append(f"{fname}: the gate's tag verification does not set DEFAULT_REF to the fetched default branch")
    find_step(fname, steps, PLAN_RE, "the gate does not run the dist plan check", errors)
    find_step(fname, steps, DENY_RE, "the gate has no step whose only command is `cargo deny check`", errors)
    find_step(fname, steps, PROFILE_RE, "the gate does not build with the dist profile", errors)


def check_checkouts(fname, jobs, errors):
    for name in ("gate", "build", "formula-build", "draft-release"):
        if name not in jobs:
            continue
        checkouts = [s for s in parse_steps(jobs[name]) if (s["uses"] or "").startswith("actions/checkout@")]
        if not checkouts:
            errors.append(f"{fname}: job {name} has no checkout step")
        for step in checkouts:
            if not any(re.match(r"^\s+ref:\s*\$\{\{\s*github\.sha\s*\}\}\s*$", l) for l in step["with"]):
                errors.append(f"{fname}: the checkout of job {name} does not use ref: ${{{{ github.sha }}}}")
            if name != "gate" and not any(re.match(r"^\s+persist-credentials:\s*false\s*$", l) for l in step["with"]):
                errors.append(f"{fname}: the checkout of job {name} does not use persist-credentials: false")


def check_matrix(fname, jobs, errors):
    text = "\n".join(jobs.get("build", []))
    found = re.findall(r"\{\s*target:\s*(\S+?),\s*runner:\s*(\S+?)\s*\}", text)
    if len(found) != len(TARGETS) or sorted(t for t, _ in found) != sorted(TARGETS):
        errors.append(f"{fname}: the build matrix must have exactly the targets {TARGETS}, found {[t for t, _ in found]}")
    for target, runner in found:
        if target in RUNNERS and runner != RUNNERS[target]:
            errors.append(f"{fname}: {target} must build on {RUNNERS[target]}, not {runner}")
    if text.count("target:") != len(found):
        errors.append(f"{fname}: a matrix entry has a form that the check cannot read")


def check_draft_and_formula_build(fname, jobs, errors):
    if "formula-build" not in jobs:
        errors.append(f"{fname}: the job `formula-build` is missing")
    else:
        needs = job_needs(jobs["formula-build"])
        for need in ("gate", "build"):
            if need not in needs:
                errors.append(f"{fname}: job formula-build does not need {need}")
    if "draft-release" in jobs:
        needs = job_needs(jobs["draft-release"])
        for need in ("gate", "build", "formula-build"):
            if need not in needs:
                errors.append(f"{fname}: job draft-release does not need {need}")
        for step in parse_steps(jobs["draft-release"]):
            if step["run"] is not None and DRAFT_FORBIDDEN_RE.search(step["run"]):
                errors.append(f"{fname}: the draft-release job runs a build tool, an installer or a download "
                              f"(`{step['run'].strip().splitlines()[0][:50]}`)")
    # The token: only in the env of the step "Create the draft release" of the draft-release job.
    for job, job_lines in jobs.items():
        skip = False
        for line in job_lines:
            if line.strip() and indent_of(line) <= 4:
                skip = False
            if indent_of(line) == 6 and line.lstrip().startswith("- "):
                skip = job == "draft-release" and line.strip() == "- name: Create the draft release"
            if not skip and TOKEN_RE.search(line):
                errors.append(f"{fname}: job {job} uses a token or a secret outside the step "
                              f"\"Create the draft release\" (`{line.strip()[:50]}`)")


def check_release(fname, text, lines, blocks, jobs, errors):
    for need in ("gate", "draft-release", "attest", "formula-build"):
        if need not in jobs:
            errors.append(f"{fname}: the job `{need}` is missing")
    if "gate" in jobs:
        for name in jobs:
            if name != "gate" and not needs_gate(name, jobs):
                errors.append(f"{fname}: job {name} does not need the gate job")
    runs = [(job, run) for job, run in run_texts(jobs)]
    create = [(job, l) for job, run in runs for l in re.sub(r"\\\n\s*", " ", run).splitlines()
              if re.search(r"gh\s+release\s+create", l)]
    if not create:
        errors.append(f"{fname}: no `gh release create` step")
    for job, l in create:
        if "--draft" not in l or "--verify-tag" not in l:
            errors.append(f"{fname}: `gh release create` needs --draft and --verify-tag")
        if job != "draft-release":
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
    draft_runs = [s["run"] for s in parse_steps(jobs.get("draft-release", [])) if s["run"] is not None]
    if not any(l == THREE_LINES for run in draft_runs for l in run.splitlines()):
        errors.append(f"{fname}: the draft-release job does not check that SHA256SUMS has three lines")
    check_draft_and_formula_build(fname, jobs, errors)
    for line in blocks.get("env", []):
        if TOKEN_RE.search(line):
            errors.append(f"{fname}: the top-level env has a token or a secret (`{line.strip()[:50]}`)")
    check_gate(fname, jobs, errors)
    check_checkouts(fname, jobs, errors)
    check_matrix(fname, jobs, errors)
    if "HOMEBREW_TAP_TOKEN" in text:
        errors.append(f"{fname}: only the formula workflow may read the tap secret")


def check_formula(fname, text, jobs, errors):
    if len(jobs) != 1:
        errors.append(f"{fname}: expected one job, found {sorted(jobs)}")
    if any(job_needs(l) for l in jobs.values()):
        errors.append(f"{fname}: the formula job must not need another job")
    push = push_step(jobs)
    if push is None:
        errors.append(f"{fname}: the tap secret HOMEBREW_TAP_TOKEN is not used in the env of a step")
    else:
        inside = sum(1 for l in push["raw"] if "HOMEBREW_TAP_TOKEN" in l)
        total = sum(1 for l in text.splitlines() if "HOMEBREW_TAP_TOKEN" in strip_comment(l))
        if total != inside:
            errors.append(f"{fname}: HOMEBREW_TAP_TOKEN is used outside the push step")
        if not any(re.match(r"^\s+HOMEBREW_TAP_TOKEN:\s*\$\{\{\s*secrets\.HOMEBREW_TAP_TOKEN\s*\}\}\s*$", l)
                   for l in push["env"]):
            errors.append(f"{fname}: the push step does not read the tap secret from its env")
        if push["if"] is None or not re.fullmatch(PUSH_CONDITION_RE, push["if"]):
            errors.append(f"{fname}: the push step needs the condition `if: steps.check.outputs.go == 'true'`")
    if "hydra-radio.rb" not in text:
        errors.append(f"{fname}: the formula asset is not checked")
    check = []
    for lines in jobs.values():
        for s in parse_steps(lines):
            if re.search(r"\bid:\s*check\b", "\n".join(s["raw"])):
                check.append(s)
    run = check[0]["run"] or "" if check else ""
    if not check:
        errors.append(f"{fname}: the formula job has no step with the id `check`")
    if not any(re.match(PRERELEASE_ENV_RE, l) for lines in jobs.values() for l in job_fields(lines).get("env", ("", []))[1]):
        errors.append(f"{fname}: the formula job does not read PRERELEASE from github.event.release.prerelease")
    if not re.search(r"prerelease", run) or 'PRERELEASE:-}" = "true"' not in run:
        errors.append(f"{fname}: the check step does not stop for a prerelease")
    if not re.search(r"is not a version tag", run):
        errors.append(f"{fname}: no stop with a reason for a tag that is not a version tag")
    if not re.search(r"grep -qx 'hydra-radio\.rb'", run):
        errors.append(f"{fname}: the check step does not look for the hydra-radio.rb asset")
    for l in run.splitlines():
        if "gh release view" in l and not ASSET_QUERY_RE.match(l):
            errors.append(f"{fname}: a failed query of the release assets must end the step with an error: "
                          "`name=\"$(gh release view ...)\" || { echo \"::error::...\"; exit 1; }`")
    if "gh release view" not in run:
        errors.append(f"{fname}: the check step does not query the release assets")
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
    check_keys(fname, lines, jobs, errors)
    check_forms(fname, jobs, errors)
    check_permissions(fname, kind, blocks, jobs, errors)
    check_text_rules(fname, text, errors)
    check_runs(fname, kind, jobs, errors)
    if kind == "release":
        check_release(fname, text, lines, blocks, jobs, errors)
    else:
        check_formula(fname, text, jobs, errors)


def check_cargo_profile(root, errors):
    path = root / "Cargo.toml"
    if not path.is_file():
        errors.append("Cargo.toml is missing")
        return
    m = re.search(r"^\[profile\.dist\]\s*\n(.*?)(?=^\[|\Z)", path.read_text(), re.M | re.S)
    if not m:
        errors.append("Cargo.toml: the [profile.dist] section is missing")
        return
    if not re.search(r'^inherits\s*=\s*"release"\s*$', m.group(1), re.M):
        errors.append('Cargo.toml: [profile.dist] must have inherits = "release"')
    if not re.search(r'^lto\s*=\s*"thin"\s*$', m.group(1), re.M):
        errors.append('Cargo.toml: [profile.dist] must have lto = "thin"')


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
    if not re.search(r'^formula\s*=\s*"hydra-radio"', text, re.M):
        errors.append('dist-workspace.toml: formula must be "hydra-radio", the name that the workflows use')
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


def check_deny_pin(root, release, errors):
    """The gate installs cargo-deny before tools/ci.sh, at the version that tools/ci.sh pins."""
    ci = root / "tools" / "ci.sh"
    pin = DENY_PIN_RE.search(ci.read_text()) if ci.is_file() else None
    if not pin:
        errors.append('tools/ci.sh: no cargo-deny pin of the form DENY_VERSION="X.Y.Z"')
        return
    if not release.is_file():
        return
    lines = code_lines(release.read_text())
    jobs = split_jobs(top_blocks(lines).get("jobs", []))
    steps = parse_steps(jobs.get("gate", []))
    install = [i for i, s in enumerate(steps) if s["run"] and DENY_INSTALL_RE.search(s["run"])]
    if not install:
        errors.append("release.yml: the gate does not install cargo-deny with `cargo install --locked --version`")
        return
    ci_steps = [i for i, s in enumerate(steps) if s["run"] is not None and re.fullmatch(CI_RE, s["run"].strip())]
    if ci_steps and install[0] > ci_steps[0]:
        errors.append("release.yml: the gate installs cargo-deny after it runs tools/ci.sh")
    command = DENY_INSTALL_RE.search(steps[install[0]]["run"]).group(0)
    version = re.search(r"--version[ =](\S+)", command)
    if "--locked" not in command or not version:
        errors.append("release.yml: the gate must install cargo-deny with `--locked` and `--version`")
    elif version.group(1) != pin.group(1):
        errors.append(f"release.yml installs cargo-deny {version.group(1)}, but tools/ci.sh pins {pin.group(1)}")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--root", default=str(Path(__file__).resolve().parent.parent))
    ap.add_argument("--workflows", help="the folder of the workflow files")
    args = ap.parse_args(argv)
    root = Path(args.root)
    errors = []
    version = check_dist_config(root, errors)
    check_cargo_profile(root, errors)
    folder = Path(args.workflows) if args.workflows else root / ".github" / "workflows"
    release = folder / "release.yml"
    formula = folder / "formula.yml"
    for path, kind in ((release, "release"), (formula, "formula")):
        if not path.is_file():
            errors.append(f"{path.name}: not found in {folder}")
        else:
            check_workflow_file(path, kind, errors)
    check_deny_pin(root, release, errors)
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
