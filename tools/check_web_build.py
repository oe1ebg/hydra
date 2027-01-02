#!/usr/bin/env python3
"""Checks of the page (capability product-web, H14): the built files, the wasm binding and the pin of the kit's packages.

  check_web_build.py built [DIR]      scan every built file of the page (default web/app/dist)
  check_web_build.py binding [FILE]   the generated binding exports only the function `show` (default web/app/src/module/hydra_web.d.ts)
  check_web_build.py pin              the kit's JS packages are at the commit of the kit pin in Cargo.toml

The checks read text with the Python standard library only. A problem is one line on stderr, and the exit code is 1.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP = ROOT / "web" / "app"

DEVICE_APIS = "usb|serial|hid|bluetooth"
# navigator.usb, navigator?.usb, navigator . usb, navigator?.["usb"], navigator["usb"], with or without spaces
DEVICE_DOT_RE = re.compile(rf"\bnavigator\s*\??\s*\.\s*(?:{DEVICE_APIS})\b")
DEVICE_BRACKET_RE = re.compile(rf"""\bnavigator\s*(?:\?\s*\.\s*)?\[\s*["'`](?:{DEVICE_APIS})["'`]\s*\]""")
# Origin storage: localStorage, sessionStorage, indexedDB, document.cookie, the Cache API (caches) and a service worker
# registration, in the dot form, the optional-chaining form and the bracket form. The bare words in a text pass.
STORAGE_NAMES = "localStorage|sessionStorage|indexedDB|caches"
STORAGE_DOT_RE = re.compile(rf"[\w$\])]\s*\??\s*\.\s*(?:{STORAGE_NAMES})\b")
STORAGE_BRACKET_RE = re.compile(rf"""\[\s*["'`](?:{STORAGE_NAMES})["'`]\s*\]""")
STORAGE_CALL_RE = re.compile(
    r"\b(?:localStorage|sessionStorage)\s*\??\.\s*(?:getItem|setItem|removeItem|clear|key|length)\b"
    r"|\bindexedDB\s*\??\.\s*(?:open|deleteDatabase|databases|cmp)\b"
    r"|\bcaches\s*\??\.\s*(?:open|match|has|delete|keys)\b"
)
# a bare global name with a member or an index: localStorage['k'], localStorage.k = 1, indexedDB.k
STORAGE_BARE_RE = re.compile(
    rf"(?<![\w$.])(?:{STORAGE_NAMES})\s*(?:\[|\?\s*\.\s*[A-Za-z_$]|\.[A-Za-z_$])"
)
STORAGE_MEMBER_RE =re.compile(
    r"\b(?:document\s*\??\s*\.\s*cookie|navigator\s*\??\s*\.\s*serviceWorker)\b"
    r"""|\b(?:document\s*(?:\?\s*\.\s*)?\[\s*["'`]cookie|navigator\s*(?:\?\s*\.\s*)?\[\s*["'`]serviceWorker)["'`]\s*\]"""
)
CSP_META_RE = re.compile(r"<meta\b[^>]*http-equiv\s*=\s*[\"']Content-Security-Policy[\"'][^>]*>", re.I | re.S)
CONTENT_RE = re.compile(r"""\bcontent\s*=\s*(?:"([^"]*)"|'([^']*)')""", re.S)
ATTR_RE = re.compile(r"""\b(?:src|href|srcset|action|poster|data)\s*=\s*(?:"([^"]*)"|'([^']*)')""", re.I)
# an absolute URL or a URL that keeps the scheme of the page but names a host
FOREIGN_URL_RE = re.compile(r"^\s*(?:[a-z][a-z0-9+.-]*:)?//", re.I)
SCHEME_RE = re.compile(r"^\s*([a-z][a-z0-9+.-]*):", re.I)
# the loads of the wasm module and of the scripts in built code: new URL("...", import.meta.url), import("..."), fetch("...")
JS_LOAD_RES = [
    re.compile(r"""new\s+URL\(\s*["'`]([^"'`]*)["'`]\s*,\s*import\.meta\.url"""),
    re.compile(r"""\bimport\(\s*["'`]([^"'`]*)["'`]"""),
    re.compile(r"""\bfetch\(\s*["'`]([^"'`]*)["'`]"""),
    re.compile(r"""\bimportScripts\(\s*["'`]([^"'`]*)["'`]"""),
    re.compile(r"""\b(?:from|import)\s*["']([^"']*)["']"""),
    re.compile(r"""\bnew\s+(?:Worker|SharedWorker|EventSource|WebSocket)\(\s*["'`]([^"'`]*)["'`]"""),
]
CSS_URL_RE = re.compile(r"""url\(\s*["']?([^"')]*)["']?\s*\)|@import\s+["']([^"']*)["']""", re.I)


def foreign(url):
    """Whether a URL names another origin than the page: a host, or a scheme other than data: and blob:."""
    if FOREIGN_URL_RE.match(url):
        return True
    m = SCHEME_RE.match(url)
    return bool(m) and m.group(1).lower() not in ("data", "blob", "about")


def csp_problems(index_html):
    problems = []
    metas = CSP_META_RE.findall(index_html)
    if not metas:
        return ["index.html has no Content-Security-Policy meta element"]
    connect = []
    for meta in metas:
        m = CONTENT_RE.search(meta)
        policy = (m.group(1) or m.group(2) or "") if m else ""
        for directive in policy.split(";"):
            words = directive.split()
            if words and words[0].lower() == "connect-src":
                connect.append(words[1:])
    if len(connect) != 1:
        problems.append("the Content-Security-Policy must have exactly one connect-src directive")
    elif connect[0] != ["'self'"]:
        problems.append(f"connect-src must be 'self' only, found: {' '.join(connect[0]) or '(empty)'}")
    return problems


def html_url_problems(name, html):
    problems = []
    for m in ATTR_RE.finditer(html):
        value = m.group(1) if m.group(1) is not None else m.group(2)
        for part in value.split(","):
            url = part.strip().split(" ")[0] if "srcset" in m.group(0).lower() else value.strip()
            if url and foreign(url):
                problems.append(f"{name}: an attribute names another origin: {url}")
    return problems


def js_url_problems(name, text):
    problems = []
    for rx in JS_LOAD_RES:
        for m in rx.finditer(text):
            if foreign(m.group(1)):
                problems.append(f"{name}: a load names another origin: {m.group(1)}")
    return problems


def css_url_problems(name, text):
    problems = []
    for m in CSS_URL_RE.finditer(text):
        url = m.group(1) or m.group(2) or ""
        if url and foreign(url):
            problems.append(f"{name}: a style sheet names another origin: {url}")
    return problems


def device_problems(name, text):
    problems = []
    for rx in (DEVICE_DOT_RE, DEVICE_BRACKET_RE):
        for m in rx.finditer(text):
            problems.append(f"{name}: access to a device API: {' '.join(m.group(0).split())}")
    return problems


def storage_problems(name, text):
    problems = []
    for rx in (STORAGE_DOT_RE, STORAGE_BRACKET_RE, STORAGE_CALL_RE, STORAGE_BARE_RE, STORAGE_MEMBER_RE):
        for m in rx.finditer(text):
            problems.append(f"{name}: use of origin storage: {' '.join(m.group(0).split())}")
    return problems


def built_problems(dist):
    """Every problem of the built files under `dist`."""
    dist = Path(dist)
    problems = []
    index = dist / "index.html"
    if not index.is_file():
        return [f"{index} does not exist"]
    files = sorted(p for p in dist.rglob("*") if p.is_file())
    wasm = [p for p in files if p.suffix == ".wasm"]
    if not wasm:
        problems.append("the built page has no wasm module")
    for path in files:
        name = str(path.relative_to(dist))
        if path.suffix == ".wasm":
            data = path.read_bytes()
            # the module imports no navigator function: its import names are in the binary as plain text
            text = data.decode("latin-1")
        else:
            text = path.read_text(encoding="utf-8", errors="replace")
        problems += device_problems(name, text)
        problems += storage_problems(name, text)
        if path.suffix in (".html", ".htm"):
            problems += html_url_problems(name, text)
        elif path.suffix in (".js", ".mjs"):
            problems += js_url_problems(name, text)
        elif path.suffix == ".css":
            problems += css_url_problems(name, text)
    problems += csp_problems(index.read_text(encoding="utf-8"))
    return problems


EXPORT_FN_RE = re.compile(r"^export\s+(?:async\s+)?function\s+(\w+)", re.M)
EXPORT_OTHER_RE = re.compile(r"^export\s+(?:const|let|var|class)\s+(\w+)", re.M)


SHOW_SIGNATURE_RE = re.compile(r"^export\s+function\s+show\s*\(\s*bytes\s*:[^,()]+,\s*shared\s*:\s*boolean\s*\)\s*:\s*string\s*;", re.M)


def binding_problems(d_ts_text):
    """The binding exports the one function `show(bytes, shared)`, with the loaders `initSync` and the default `__wbg_init`."""
    fns = set(EXPORT_FN_RE.findall(d_ts_text)) - {"initSync"}
    fns.discard("__wbg_init")
    others = set(EXPORT_OTHER_RE.findall(d_ts_text))
    problems = []
    if fns != {"show"}:
        problems.append(f"the binding must export only the function show, found: {sorted(fns)}")
    if fns == {"show"} and not SHOW_SIGNATURE_RE.search(d_ts_text):
        problems.append("the function show must take the bytes and the flag shared (a boolean) and return a string")
    if others:
        problems.append(f"the binding exports more than functions: {sorted(others)}")
    return problems


KIT_PACKAGES = ("rigpack-js", "rigpack-ui")
KIT_REV_RE = re.compile(r'rigpack-\w+\s*=\s*\{[^}]*\brev\s*=\s*"([0-9a-f]{40})"')
COMMIT_RE = re.compile(r"(?<![0-9a-f])([0-9a-f]{40})(?![0-9a-f])")
EXACT_RE = re.compile(r"^\d+\.\d+\.\d+$")


def kit_commit(cargo_toml_text):
    """The one commit of every rigpack crate in the workspace manifest, or None when they differ."""
    revs = set(KIT_REV_RE.findall(cargo_toml_text))
    return revs.pop() if len(revs) == 1 else None


def pin_problems(cargo_toml_text, package_json_text, workspace_yaml_text, lock_exists=True):
    problems = []
    commit = kit_commit(cargo_toml_text)
    if commit is None:
        return ["the rigpack crates of the workspace manifest do not have exactly one commit"]
    package = json.loads(package_json_text)
    deps = package.get("dependencies", {})
    for name in KIT_PACKAGES:
        spec = deps.get(name)
        if spec is None:
            problems.append(f"package.json has no dependency {name}")
            continue
        m = COMMIT_RE.search(spec)
        if not m or m.group(1) != commit:
            problems.append(f"{name} is not at the kit commit {commit}: {spec}")
        if f"path:packages/{name}" not in spec:
            problems.append(f"{name} does not name its package sub-path: {spec}")
    for section in ("dependencies", "devDependencies"):
        for name, spec in package.get(section, {}).items():
            if name not in KIT_PACKAGES and not EXACT_RE.match(spec):
                problems.append(f"{name} is not at an exact version: {spec}")
    # the build of rigpack-js is the only one that pnpm may run, under its full specifier
    entries = re.findall(r"^\s+(\"[^\"]+\"|'[^']+'|\S+):\s*(\S+)\s*$", workspace_yaml_text.split("allowBuilds:", 1)[-1], re.M)
    if "allowBuilds:" not in workspace_yaml_text or len(entries) != 1:
        problems.append("pnpm-workspace.yaml must allow exactly one build")
    else:
        key, value = entries[0]
        key = key.strip("\"'")
        m = COMMIT_RE.search(key)
        if not key.startswith("rigpack-js@") or not m or m.group(1) != commit or "path:packages/rigpack-js" not in key:
            problems.append(f"the allowed build must be rigpack-js at the kit commit, under its full specifier: {key}")
        if value != "true":
            problems.append("the build of rigpack-js is not allowed (value is not true)")
    if not lock_exists:
        problems.append("web/app/pnpm-lock.yaml does not exist")
    return problems


def report(problems):
    for p in problems:
        print(f"error: {p}", file=sys.stderr)
    return 1 if problems else 0


def main(argv):
    args = argv[1:]
    mode = args[0] if args else ""
    arg = Path(args[1]) if len(args) > 1 else None
    if mode == "built":
        return report(built_problems(arg or APP / "dist"))
    if mode == "binding":
        path = arg or APP / "src" / "module" / "hydra_web.d.ts"
        if not path.is_file():
            return report([f"{path} does not exist"])
        return report(binding_problems(path.read_text(encoding="utf-8")))
    if mode == "pin":
        return report(
            pin_problems(
                (ROOT / "Cargo.toml").read_text(encoding="utf-8"),
                (APP / "package.json").read_text(encoding="utf-8"),
                (APP / "pnpm-workspace.yaml").read_text(encoding="utf-8"),
                (APP / "pnpm-lock.yaml").is_file(),
            )
        )
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
