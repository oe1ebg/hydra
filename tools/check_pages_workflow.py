#!/usr/bin/env python3
"""Checks the structure of the Pages workflow and the force flags of the Pages scripts (capability product-web, H14).

The file is `.github/workflows/pages.yml`. The check reads the text with the Python standard library only, through a
small reader for the subset of YAML that the workflow uses. It fails on

- an action that is not an actions/* action at a known full SHA with its tag as a comment, and on an official Pages
  deploy action, and on a Node version below 26 (H14.22);
- a permission that is not the exact set of its job, a job without permissions, a top-level permission, an environment,
  pull_request_target, a secret, the job token outside the deploy job and the comment job, and a build checkout that
  keeps credentials (H14.23);
- a trigger that is not exactly the listed ones, a deploy or comment job without the same-repository and Dependabot
  condition, a concurrency that cancels, and a workflow_run path that reads more than the tag or downloads an artifact
  of the triggering run (H14.26);
- an expression in a run block, and a pull request number from anything but its number (H14.27);
- a job with the token that does not check out the default branch, a deploy job with an install or a script that is not
  a Pages script (H14.28);
- a build step that fails on a tag without web/app, a release checkout that is not by refs/tags/ (H14.32);
- the size variable outside the env of the deploy job (H14.35);
- a push with a bare force flag, in the workflow and in the Pages scripts (H14.30).

Usage: check_pages_workflow.py [--file FILE]
"""
import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILE = ROOT / ".github" / "workflows" / "pages.yml"

SHA_RE = re.compile(r"^[0-9a-f]{40}$")
# The actions that the workflow may use: each at a SHA that a workflow of this repository already uses, with its tag.
KNOWN = {
    "actions/checkout": ("d23441a48e516b6c34aea4fa41551a30e30af803", "v6.1.0"),
    "actions/setup-node": ("8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce", "v7.2.0"),
    "actions/upload-artifact": ("cf430e030ddbb5b0abf93d22962f4752f3646cd9", "v7.0.2"),
    "actions/download-artifact": ("9000827ccba6bdab643e8b6fd33ac0654aef8333", "v8.0.2"),
}
PAGES_ACTIONS = ("configure-pages", "upload-pages-artifact", "deploy-pages")
USES_RE = re.compile(r"^\s*(?:-\s+)?uses:\s*(\S+?)@(\S+?)(?:\s+#\s*(.*?))?\s*$")
PERMISSIONS = {
    "build": {"contents": "read"},
    "deploy": {"contents": "write", "pull-requests": "write"},
    "comment": {"contents": "read", "pull-requests": "write"},
}
TOKEN_JOBS = ("deploy", "comment")
TOKEN_RE = re.compile(r"github\.token|\bGITHUB_TOKEN\b|\bGH_TOKEN\b")
TRIGGERS = {
    "pull_request": {"types": ["closed", "opened", "reopened", "synchronize"]},
    "push": {"branches": ["main"]},
    "release": {"types": ["deleted", "edited", "published"]},
    "workflow_run": {"workflows": ["Release"], "types": ["completed"]},
    "workflow_dispatch": None,
    "schedule": "list",
}
WORKFLOW_RUN_FIELDS = {"head_branch", "event", "conclusion"}
SAME_REPO = "github.event.pull_request.head.repo.full_name == github.repository"
FORBIDDEN = [
    (re.compile(r"\bsecrets\b"), "the workflow uses secrets"),
    (re.compile(r"\bgh\s+api\b|api\.github\.com|\bcurl\b|\bwget\b"), "a step calls an API"),
    (re.compile(r"/actions/(?:runs|artifacts)\b|/artifacts\b"), "a step uses the artifacts API of a run"),
    (re.compile(r"/dev/(tty|cu)"), "a step opens a device"),
    (re.compile(r"\bpull_request_target\b"), "the workflow uses pull_request_target"),
]
INSTALLERS_RE = re.compile(r"\b(?:npm|pnpm|yarn|npx|cargo|rustup|pip3?|make|brew|apt(?:-get)?)\b")
PYTHON_RE = re.compile(r"\bpython3?\s+((?:-\S+\s+)*)(\S+)")
PAGES_SCRIPT_RE = re.compile(r"^tools/(?:pages_[a-z_]+|check_web_build)\.py$")
PR_REF_RE = re.compile(r"pull_request|head_ref|head\.|head_sha|github\.sha|github\.ref|merge|workflow_run|release|\.number")
BUILD_STEP_RE = re.compile(r"\b(?:pnpm|npm|cargo|rustup|tar)\b")
RUNNER = "ubuntu-22.04"
JOB_KEYS = {"name", "needs", "if", "runs-on", "permissions", "outputs", "steps"}
STEP_KEYS = {"uses", "with", "id", "name", "run", "if", "env"}
EXPECTED_IF = {
    "deploy": "${{ !cancelled() && needs.build.result != 'failure' && (github.event_name != 'pull_request' || "
    "(github.event.pull_request.head.repo.full_name == github.repository && github.event.pull_request.user.login != "
    "'dependabot[bot]')) && (github.event_name != 'workflow_run' || (github.event.workflow_run.event == 'push' && "
    "github.event.workflow_run.conclusion == 'success')) }}",
    "comment": "${{ always() && needs.build.result == 'failure' && github.event_name == 'pull_request' && "
    "github.event.pull_request.head.repo.full_name == github.repository && "
    "github.event.pull_request.user.login != 'dependabot[bot]' }}",
}
PR_FIELD_RE = re.compile(r"pull_request(?![\w])(?!\.(?:number|merged)(?![\w.\[]))")
ENV_NAME_RE = re.compile(r"^PAGES_\w+$|^GITHUB_TOKEN$")
RUN_WORDS = {"sh", "bash", "node", "tar", "eval", "source", "git"}
WORD_SPLIT_RE = re.compile(r"[\s;|&()<>\"'`={}]+")
FORCE_RE = re.compile(r"--force(?![-\w])|\s-f\b|\s\+\S+:")


class YamlError(Exception):
    pass


def cut_comment(text):
    """The text without a trailing ' #' comment that is outside quotes."""
    single = double = False
    for i, ch in enumerate(text):
        if ch == "'" and not double:
            single = not single
        elif ch == '"' and not single:
            double = not double
        elif ch == "#" and not single and not double and (i == 0 or text[i - 1] in " \t"):
            return text[:i].rstrip()
    return text.rstrip()


def scalar(text):
    text = cut_comment(text.strip())
    if len(text) >= 2 and text[0] == text[-1] and text[0] in "'\"":
        return text[1:-1].replace("''", "'") if text[0] == "'" else text[1:-1]
    if text == "{}":
        return {}
    if text == "[]":
        return []
    if text.startswith("[") and text.endswith("]"):
        return [scalar(p) for p in text[1:-1].split(",") if p.strip()]
    return text


KEY_RE = re.compile(r"^([A-Za-z0-9_.\-]+):(?:\s+(.*))?$")
BLOCK_RE = re.compile(r"^[|>][+-]?$")


class Reader:
    """A reader for maps, lists, plain and quoted scalars and block scalars."""

    def __init__(self, text):
        self.lines = text.splitlines()
        self.i = 0

    def skip(self):
        while self.i < len(self.lines) and (not self.lines[self.i].strip() or self.lines[self.i].lstrip().startswith("#")):
            self.i += 1

    @staticmethod
    def indent(line):
        return len(line) - len(line.lstrip(" "))

    def node(self):
        self.skip()
        line = self.lines[self.i]
        if line.strip().startswith("- ") or line.strip() == "-":
            return self.seq(self.indent(line))
        return self.mapping(self.indent(line))

    def seq(self, ind):
        out = []
        while True:
            self.skip()
            if self.i >= len(self.lines):
                break
            line = self.lines[self.i]
            s = line.strip()
            if self.indent(line) != ind or not (s.startswith("- ") or s == "-"):
                break
            rest = s[1:].strip()
            if not rest:
                self.i += 1
                out.append(self.node())
            elif KEY_RE.match(cut_comment(rest)) and not rest.startswith(("'", '"')):
                offset = len(s) - len(s[1:].lstrip())
                self.lines[self.i] = " " * (ind + offset) + rest
                out.append(self.mapping(ind + offset))
            else:
                out.append(scalar(rest))
                self.i += 1
        return out

    def mapping(self, ind):
        out = {}
        while True:
            self.skip()
            if self.i >= len(self.lines):
                break
            line = self.lines[self.i]
            if self.indent(line) < ind:
                break
            if self.indent(line) > ind:
                raise YamlError(f"line {self.i + 1}: unexpected indentation")
            m = KEY_RE.match(cut_comment(line.strip())) or KEY_RE.match(line.strip())
            if not m or line.strip().startswith("- "):
                if line.strip().startswith("- "):
                    break
                raise YamlError(f"line {self.i + 1}: not a key")
            key, value = m.group(1), m.group(2)
            if key in out:
                raise YamlError(f"line {self.i + 1}: the key {key} is twice in one map")
            self.i += 1
            value = None if value is None else value.strip()
            if value is None or cut_comment(value) == "":
                self.skip()
                nxt = self.lines[self.i] if self.i < len(self.lines) else None
                if nxt is not None and (self.indent(nxt) > ind or (self.indent(nxt) == ind and nxt.strip().startswith("- "))):
                    out[key] = self.node()
                else:
                    out[key] = None
            elif BLOCK_RE.match(cut_comment(value)):
                out[key] = self.block(ind)
            else:
                out[key] = scalar(value)
        return out

    def block(self, ind):
        body = []
        while self.i < len(self.lines) and (not self.lines[self.i].strip() or self.indent(self.lines[self.i]) > ind):
            body.append(self.lines[self.i])
            self.i += 1
        inner = [self.indent(l) for l in body if l.strip()]
        cut = min(inner) if inner else 0
        return "\n".join(l[cut:] for l in body).rstrip("\n") + "\n"


def parse_yaml(text):
    reader = Reader(text)
    reader.skip()
    if reader.i >= len(reader.lines):
        raise YamlError("empty file")
    data = reader.node()
    reader.skip()
    if reader.i < len(reader.lines):
        raise YamlError(f"line {reader.i + 1}: text that is not part of the document")
    if not isinstance(data, dict):
        raise YamlError("the top level is not a map")
    return data


def code_of(text):
    return "\n".join("" if l.lstrip().startswith("#") else cut_comment(l) for l in text.splitlines())


def as_steps(job):
    steps = job.get("steps") if isinstance(job, dict) else None
    return [s for s in steps if isinstance(s, dict)] if isinstance(steps, list) else []


def trigger_problems(wf):
    on = wf.get("on")
    if not isinstance(on, dict):
        return ["the workflow has no triggers"]
    problems = []
    if set(on) != set(TRIGGERS):
        problems.append(f"the triggers must be exactly {sorted(TRIGGERS)}, found {sorted(on)}")
    for name, want in TRIGGERS.items():
        got = on.get(name)
        if name not in on:
            continue
        if want is None:
            if got not in (None, {}):
                problems.append(f"the trigger {name} has a filter")
        elif want == "list":
            if not isinstance(got, list) or len(got) != 1 or not isinstance(got[0], dict) or set(got[0]) != {"cron"}:
                problems.append("the trigger schedule must be one daily cron")
        else:
            if not isinstance(got, dict) or set(got) != set(want):
                problems.append(f"the trigger {name} must have exactly the keys {sorted(want)}")
                continue
            for key, values in want.items():
                found = got[key]
                found = sorted(found) if isinstance(found, list) else found
                if found != sorted(values):
                    problems.append(f"the trigger {name} must have {key} {values}, found {found}")
    return problems


def action_problems(raw):
    problems = []
    for line in raw:
        if line.lstrip().startswith("#"):
            continue
        m = USES_RE.match(line)
        if not m:
            continue
        action, ref, tag = m.group(1), m.group(2), m.group(3)
        if action.split("/")[-1] in PAGES_ACTIONS:
            problems.append(f"{action} is an official Pages deploy action")
        if not action.startswith("actions/"):
            problems.append(f"{action} is not an actions/* action")
            continue
        if not SHA_RE.match(ref):
            problems.append(f"{action} is not pinned to a full commit SHA: {ref}")
            continue
        known = KNOWN.get(action)
        if known is None:
            problems.append(f"{action} is not one of the known actions")
            continue
        if ref != known[0]:
            problems.append(f"{action} is not at a known SHA ({known[0]})")
        if tag is None or tag.split()[0] != known[1]:
            problems.append(f"{action} has no tag comment {known[1]}")
    return problems


def run_words(run):
    """The refused words that a run block holds as a command word (a path counts by its last part), outside comments."""
    found = set()
    for token in WORD_SPLIT_RE.split(code_of(run)):
        last = token.rsplit("/", 1)[-1]
        if last in RUN_WORDS:
            found.add(last)
    return sorted(found)


def env_problems(name, job, steps):
    """Env names of the token jobs: PAGES_* or GITHUB_TOKEN. Env values read only the number and merged of the pull request."""
    problems = []
    blocks = [job.get("env")] + [s.get("env") for s in steps]
    for env in blocks:
        if env is None:
            continue
        if not isinstance(env, dict):
            problems.append(f"job {name} has an env that is not a map")
            continue
        for key, value in env.items():
            if not ENV_NAME_RE.match(key):
                problems.append(f"job {name} has the env name {key}: only PAGES_* and GITHUB_TOKEN")
            for hit in PR_FIELD_RE.finditer(str(value)):
                tail = re.match(r"[\w.\[\]']*", str(value)[hit.end():]).group(0)
                problems.append(f"job {name}: env {key} reads pull_request{tail}: only pull_request.number and .merged")
    return problems


def job_problems(name, job):
    problems = []
    steps = as_steps(job)
    dump = json.dumps(job)
    perms = job.get("permissions")
    if perms is None:
        problems.append(f"job {name} has no permissions block")
    elif name in PERMISSIONS and perms != PERMISSIONS[name]:
        problems.append(f"job {name} must have exactly the permissions {PERMISSIONS[name]}, found {perms}")
    if isinstance(perms, dict):
        for key in ("pages", "id-token"):
            if perms.get(key) == "write":
                problems.append(f"job {name} has the permission {key}: write")
    if "environment" in job:
        problems.append(f"job {name} has an environment")
    for key in ("container", "services"):
        if key in job:
            problems.append(f"job {name} has {key}:")
    if job.get("runs-on") != RUNNER:
        problems.append(f"job {name} must have runs-on: {RUNNER}, found {job.get('runs-on')}")
    for key in sorted(set(job) - JOB_KEYS - {"environment", "container", "services"}):
        problems.append(f"job {name} has the key {key}: it may have only {sorted(JOB_KEYS)}")
    for step in steps:
        for key in sorted(set(step) - STEP_KEYS):
            problems.append(f"job {name} has a step with the key {key}: a step may have only {sorted(STEP_KEYS)}")
    if name in EXPECTED_IF and job.get("if") != EXPECTED_IF[name]:
        problems.append(f"job {name} has an if that is not the expected text")
    if name in TOKEN_JOBS:
        problems += env_problems(name, job, steps)
    if name not in TOKEN_JOBS and TOKEN_RE.search(dump):
        problems.append(f"job {name} uses the job token")
    if name not in PERMISSIONS:
        problems.append(f"the workflow has the job {name}: it may have only build, deploy and comment")
    for step in steps:
        run = step.get("run")
        if isinstance(run, str) and "${{" in run:
            problems.append(f"job {name} has an expression in a run block: {run.strip().splitlines()[0][:60]}")
        env = step.get("env")
        if isinstance(env, dict):
            pr = env.get("PAGES_PR")
            if pr is not None and pr != "${{ github.event.pull_request.number }}":
                problems.append(f"job {name}: PAGES_PR must come from github.event.pull_request.number only")
        uses = step.get("uses", "")
        if isinstance(uses, str) and uses.startswith("actions/checkout@"):
            with_ = step.get("with") or {}
            ref = str(with_.get("ref", ""))
            if name == "build" and with_.get("persist-credentials") != "false":
                problems.append("a checkout in the build job does not set persist-credentials: false")
            if name == "comment" and with_.get("persist-credentials") != "false":
                problems.append("a checkout in the comment job does not set persist-credentials: false")
            names = len(re.findall(r"tag_name|head_branch", ref))
            if names and names != len(re.findall(r"format\('refs/tags/\{0\}',\s*github\.event\.[\w.]+\)", ref)):
                problems.append("a release checkout is not by refs/tags/TAG")
            for key in sorted(set(with_) - {"ref", "persist-credentials"}):
                problems.append(f"a checkout in job {name} has the input {key}: only ref and persist-credentials")
            if name in TOKEN_JOBS:
                if ref != "refs/heads/main":
                    problems.append(f"job {name} does not check out the default branch only")
            elif TOKEN_RE.search(dump):
                if not (ref == "refs/heads/main" or "default_branch" in ref) or PR_REF_RE.search(ref.replace("default_branch", "")):
                    problems.append(f"job {name} does not check out the default branch only")
        if isinstance(uses, str) and uses.startswith("actions/download-artifact@"):
            with_ = step.get("with") or {}
            for key in ("run-id", "github-token", "repository"):
                if key in with_:
                    problems.append(f"download-artifact has the input {key}: no artifact of another run")
    if name in TOKEN_JOBS:
        if not any(isinstance(s.get("uses"), str) and s["uses"].startswith("actions/checkout@") for s in steps):
            problems.append(f"job {name} does not check out the default branch")
        cond = str(job.get("if", ""))
        if name == "deploy" or name == "comment":
            if SAME_REPO not in cond:
                problems.append(f"job {name} does not require that a pull request comes from this repository")
            if "dependabot" not in cond:
                problems.append(f"job {name} does not skip a pull request of Dependabot")
        if name == "deploy" and "workflow_run" in (json.dumps(job)) and not (
            "workflow_run.event == 'push'" in cond and "workflow_run.conclusion == 'success'" in cond
        ):
            problems.append("job deploy does not require a successful push run for workflow_run")
        for step in steps:
            uses = str(step.get("uses", ""))
            if name == "deploy" and uses and not uses.startswith(("actions/checkout@", "actions/download-artifact@")):
                problems.append(f"job deploy uses {uses.split('@')[0]}: it may use only checkout and download-artifact")
            run = step.get("run")
            if not isinstance(run, str):
                continue
            for word in run_words(run):
                problems.append(f"job {name} has the word {word} in a run block")
            if INSTALLERS_RE.search(run):
                problems.append(f"job {name} runs an installer or build tool")
            for flags, target in PYTHON_RE.findall(run):
                if not PAGES_SCRIPT_RE.match(target):
                    problems.append(f"job {name} runs a script that is not a Pages script of the default branch: {target}")
    if name == "build":
        probe = [s for s in steps if s.get("id") == "probe"]
        if not probe or "web/app" not in str(probe[0].get("run", "")):
            problems.append("the build job has no step `probe` that looks for web/app")
        else:
            after = steps[steps.index(probe[0]) + 1 :]
            for step in after:
                needs_guard = bool(BUILD_STEP_RE.search(str(step.get("run", "")))) or str(step.get("uses", "")).startswith(
                    ("actions/setup-node@", "actions/upload-artifact@")
                )
                if needs_guard and "steps.probe.outputs.built == 'yes'" not in str(step.get("if", "")):
                    problems.append(
                        f"the build step `{step.get('name', step.get('uses', 'unnamed'))}` fails on a tag without web/app: it has no guard"
                    )
        if not any(str(s.get("uses", "")).startswith("actions/upload-artifact@") for s in steps):
            problems.append("the build job does not upload the page")
    return problems


def force_problems(text):
    """A push with a bare force flag: --force, -f or a refspec with a leading +."""
    problems = []
    for n, line in enumerate(code_of(text).splitlines(), 1):
        if re.search(r"\bpush\b", line) and FORCE_RE.search(line):
            problems.append(f"line {n}: a push with a bare force flag")
    return problems


def script_problems(name, text):
    problems = [f"{name}: {p}" for p in force_problems(text)]
    if name == "pages_publish.py" and "--force-with-lease=" not in text:
        problems.append(f"{name}: the push does not name the commit it replaces with --force-with-lease")
    return problems


def problems_of(text):
    raw = text.splitlines()
    code = code_of(text)
    problems = action_problems(raw)
    for rx, why in FORBIDDEN:
        if rx.search(code):
            problems.append(why)
    problems += force_problems(text)
    try:
        wf = parse_yaml(text)
    except YamlError as error:
        return problems + [f"the workflow cannot be read: {error}"]
    extra = set(wf) - {"name", "on", "concurrency", "jobs"}
    if "permissions" in wf:
        problems.append("the top level has permissions")
    if extra - {"permissions"}:
        problems.append(f"the top level has the keys {sorted(extra - {'permissions'})}")
    problems += trigger_problems(wf)
    conc = wf.get("concurrency")
    if not isinstance(conc, dict) or conc.get("cancel-in-progress") != "false":
        problems.append("the concurrency must set cancel-in-progress: false")
    elif "github.event.pull_request.number" not in str(conc.get("group")) or re.search(
        r"head_ref|head\.ref|title|\.body", str(conc.get("group"))
    ):
        problems.append("the concurrency group of a pull request must use its number only")
    if re.search(r"cancel-in-progress:\s*(?!false\b)\S", code):
        problems.append("a concurrency cancels a running job")
    jobs = wf.get("jobs")
    if not isinstance(jobs, dict):
        return problems + ["the workflow has no jobs"]
    for name in PERMISSIONS:
        if name not in jobs:
            problems.append(f"the workflow has no job {name}")
    for name, job in jobs.items():
        if isinstance(job, dict):
            problems += job_problems(name, job)
    # the workflow_run path reads the tag, the event and the conclusion of the run and nothing else
    for field in sorted(set(re.findall(r"github\.event\.workflow_run\.(\w+)", code)) - WORKFLOW_RUN_FIELDS):
        problems.append(f"the workflow reads github.event.workflow_run.{field}: only the tag, the event and the conclusion")
    # the size variable: only in the env of the deploy job
    allowed = len(re.findall(r"PAGES_SIZE_LIMIT_MB: \$\{\{ vars\.PAGES_SIZE_LIMIT_MB \}\}", code))
    if len(re.findall(r"\bvars\.", code)) != allowed or (
        allowed and "PAGES_SIZE_LIMIT_MB" not in json.dumps(jobs.get("deploy", {}))
    ) or any("vars." in json.dumps(jobs.get(n, {})) for n in ("build", "comment")):
        problems.append("a repository variable is read outside the env of the deploy job")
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
    if args.file == str(FILE):
        for script in sorted((ROOT / "tools").glob("pages_*.py")):
            problems += script_problems(script.name, script.read_text(encoding="utf-8"))
    for p in problems:
        print(f"error: {p}", file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
