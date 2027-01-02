#!/usr/bin/env python3
"""Tests for tools/check_web_build.py: each check passes for a clean input and fails for each planted defect."""
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import check_web_build as cwb  # noqa: E402

CSP = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; img-src 'self' data:"
INDEX = (
    '<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="%s">'
    '<script type="module" crossorigin src="./assets/index.js"></script>'
    '<link rel="stylesheet" href="./assets/index.css"></head><body><div id="app"></div></body></html>'
)
JS = 'const u=new URL("hydra_web_bg.wasm",import.meta.url);const ns="http://www.w3.org/2000/svg";export{u,ns};'
COMMIT = "a" * 40
OTHER = "b" * 40
CARGO = (
    "[workspace.dependencies]\n"
    f'rigpack-codec = {{ git = "https://github.com/oe1ebg/rigpack", rev = "{COMMIT}" }}\n'
    f'rigpack-io = {{ git = "https://github.com/oe1ebg/rigpack", rev = "{COMMIT}", default-features = false }}\n'
)


def package(commit=COMMIT, tool="5.1.2"):
    spec = "github:oe1ebg/rigpack#%s&path:packages/%s"
    return json.dumps(
        {
            "dependencies": {"rigpack-js": spec % (commit, "rigpack-js"), "rigpack-ui": spec % (commit, "rigpack-ui"), "svelte": "5.59.2"},
            "devDependencies": {"vitest": tool},
        }
    )


def workspace(commit=COMMIT, value="true", extra=""):
    key = f"rigpack-js@https://codeload.github.com/oe1ebg/rigpack/tar.gz/{commit}#path:packages/rigpack-js"
    return f'allowBuilds:\n  "{key}": {value}\n{extra}'


class BuiltTest(unittest.TestCase):
    def setUp(self):
        self.dist = Path(tempfile.mkdtemp(prefix="hydra-dist."))
        self.addCleanup(shutil.rmtree, self.dist, True)
        (self.dist / "assets").mkdir()
        self.write("index.html", INDEX % CSP)
        self.write("assets/index.js", JS)
        self.write("assets/index.css", "body{background:url(./bg.png)}")
        (self.dist / "assets" / "hydra_web_bg.wasm").write_bytes(b"\0asm\1\0\0\0")

    def write(self, name, text):
        (self.dist / name).write_text(text, encoding="utf-8")

    def problems(self):
        return cwb.built_problems(self.dist)

    def test_a_clean_page_passes(self):
        self.assertEqual(self.problems(), [])

    def test_each_form_of_a_device_call_fails(self):
        forms = [
            "navigator.usb",
            "navigator?.usb",
            "navigator . serial",
            "navigator ?. hid",
            'navigator["bluetooth"]',
            "navigator?.['usb']",
            "navigator ?. [ `serial` ]",
            "window.navigator.usb.requestDevice()",
            "navigator?.serial?.requestPort()",
        ]
        for form in forms:
            with self.subTest(form=form):
                self.write("assets/index.js", JS + f"\nfoo({form});")
                self.assertTrue(any("device API" in p for p in self.problems()), form)

    def test_a_device_call_in_a_html_file_and_in_the_wasm_module_fails(self):
        self.write("assets/index.js", JS)
        self.write("index.html", (INDEX % CSP).replace("</body>", "<script>navigator?.usb</script></body>"))
        self.assertTrue(any("device API" in p for p in self.problems()))
        self.write("index.html", INDEX % CSP)
        (self.dist / "assets" / "hydra_web_bg.wasm").write_bytes(b"\0asm\1\0\0\0navigator.serial")
        self.assertTrue(any("device API" in p for p in self.problems()))

    def test_the_words_alone_pass(self):
        self.write("assets/index.js", JS + '\nconst a="the usb and serial words", b="navigator";')
        self.assertEqual(self.problems(), [])

    def test_each_form_of_origin_storage_fails(self):
        forms = [
            "window.localStorage",
            "self?.sessionStorage",
            'window["indexedDB"]',
            "globalThis?.['localStorage']",
            "localStorage.getItem('a')",
            "sessionStorage . setItem('a','b')",
            "indexedDB.open('db')",
            "document.cookie",
            "document?.cookie",
            'document["cookie"]',
            "caches.open('c')",
            "window.caches",
            "navigator.serviceWorker.register('/sw.js')",
            "navigator?.serviceWorker",
            'navigator["serviceWorker"]',
        ]
        for form in forms:
            with self.subTest(form=form):
                self.write("assets/index.js", JS + f"\nfoo({form});")
                self.assertTrue(any("origin storage" in p for p in self.problems()), form)

    def test_origin_storage_in_a_html_file_and_in_the_wasm_module_fails(self):
        self.write("index.html", (INDEX % CSP).replace("</body>", "<script>document.cookie='a=b'</script></body>"))
        self.assertTrue(any("origin storage" in p for p in self.problems()))
        self.write("index.html", INDEX % CSP)
        (self.dist / "assets" / "hydra_web_bg.wasm").write_bytes(b"\0asm\1\0\0\0window.localStorage")
        self.assertTrue(any("origin storage" in p for p in self.problems()))

    def test_the_storage_words_alone_pass(self):
        self.write("assets/index.js", JS + '\nconst a="no localStorage, sessionStorage, indexedDB, cookie, caches or service worker.";')
        self.assertEqual(self.problems(), [])

    def test_a_missing_csp_fails(self):
        self.write("index.html", INDEX.replace("<meta", "<!-- --><meta name='x'").replace("http-equiv", "data-x") % CSP)
        self.assertTrue(any("no Content-Security-Policy" in p for p in self.problems()))

    def test_a_connect_src_with_another_source_fails(self):
        for csp in (
            CSP.replace("connect-src 'self'", "connect-src 'self' https://example.invalid"),
            CSP.replace("connect-src 'self'", "connect-src *"),
            CSP.replace("; connect-src 'self'", ""),
            CSP + "; connect-src 'self'",
        ):
            with self.subTest(csp=csp):
                self.write("index.html", INDEX % csp)
                self.assertTrue(any("connect-src" in p for p in self.problems()), csp)

    def test_another_origin_in_an_attribute_fails(self):
        for attr in (
            '<script src="https://example.invalid/a.js"></script>',
            '<link rel="stylesheet" href="//example.invalid/a.css">',
            '<img src="http://example.invalid/a.png">',
        ):
            with self.subTest(attr=attr):
                self.write("index.html", (INDEX % CSP).replace("</head>", attr + "</head>"))
                self.assertTrue(any("another origin" in p for p in self.problems()), attr)

    def test_another_origin_in_a_load_of_the_wasm_module_fails(self):
        for code in (
            'new URL("https://example.invalid/m.wasm", import.meta.url)',
            'import("https://example.invalid/m.js")',
            'fetch("//example.invalid/m.wasm")',
            'import x from "https://example.invalid/m.js"',
        ):
            with self.subTest(code=code):
                self.write("assets/index.js", JS + "\n" + code + ";")
                self.assertTrue(any("another origin" in p for p in self.problems()), code)

    def test_another_origin_in_a_style_sheet_fails(self):
        for css in ("a{background:url(https://example.invalid/a.png)}", '@import "https://example.invalid/a.css";'):
            with self.subTest(css=css):
                self.write("assets/index.css", css)
                self.assertTrue(any("another origin" in p for p in self.problems()), css)

    def test_a_namespace_url_in_the_runtime_is_not_a_load(self):
        self.write("assets/index.js", JS + '\nconst x="https://developer.mozilla.org/docs", y="http://www.w3.org/1999/xhtml";')
        self.assertEqual(self.problems(), [])

    def test_a_page_without_the_wasm_module_fails(self):
        (self.dist / "assets" / "hydra_web_bg.wasm").unlink()
        self.assertTrue(any("no wasm module" in p for p in self.problems()))


class BindingTest(unittest.TestCase):
    D_TS = (
        "export function show(bytes: Uint8Array | number[], shared: boolean): string;\n"
        "export type InitInput = RequestInfo | URL;\n"
        "export interface InitOutput {\n  readonly memory: WebAssembly.Memory;\n}\n"
        "export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;\n"
        "export default function __wbg_init (module_or_path?: InitInput): Promise<InitOutput>;\n"
    )

    def test_the_binding_with_one_function_passes(self):
        self.assertEqual(cwb.binding_problems(self.D_TS), [])

    def test_another_exported_function_fails(self):
        self.assertTrue(cwb.binding_problems(self.D_TS + "export function identify(a: number): string;\n"))
        self.assertTrue(cwb.binding_problems(self.D_TS + "export function write(a: number): string;\n"))

    def test_the_old_signature_without_the_flag_fails(self):
        old = self.D_TS.replace(", shared: boolean", "")
        self.assertTrue(any("flag shared" in p for p in cwb.binding_problems(old)))

    def test_a_flag_of_another_type_fails(self):
        self.assertTrue(cwb.binding_problems(self.D_TS.replace("shared: boolean", "shared: number")))

    def test_a_missing_show_fails(self):
        self.assertTrue(cwb.binding_problems(self.D_TS.replace("export function show", "export function shown")))

    def test_another_kind_of_export_fails(self):
        self.assertTrue(cwb.binding_problems(self.D_TS + "export const x: number;\n"))


class PinTest(unittest.TestCase):
    def check(self, cargo=CARGO, pkg=None, ws=None, lock=True):
        return cwb.pin_problems(cargo, pkg or package(), ws or workspace(), lock)

    def test_the_pin_of_the_repository_passes(self):
        problems = cwb.pin_problems(
            (ROOT / "Cargo.toml").read_text(),
            (ROOT / "web/app/package.json").read_text(),
            (ROOT / "web/app/pnpm-workspace.yaml").read_text(),
            (ROOT / "web/app/pnpm-lock.yaml").is_file(),
        )
        self.assertEqual(problems, [])

    def test_a_consistent_pin_passes(self):
        self.assertEqual(self.check(), [])

    def test_a_package_file_with_another_commit_fails(self):
        self.assertTrue(any("kit commit" in p for p in self.check(pkg=package(OTHER))))

    def test_a_workspace_file_with_another_commit_fails(self):
        self.assertTrue(self.check(ws=workspace(OTHER)))

    def test_two_allowed_builds_fail(self):
        self.assertTrue(self.check(ws=workspace(extra='  esbuild: true\n')))

    def test_a_build_that_is_not_allowed_fails(self):
        self.assertTrue(self.check(ws=workspace(value="false")))

    def test_a_range_of_a_dev_tool_fails(self):
        self.assertTrue(self.check(pkg=package(tool="^5.1.2")))

    def test_cargo_crates_with_two_commits_fail(self):
        cargo = CARGO + f'rigpack-cli = {{ git = "https://github.com/oe1ebg/rigpack", rev = "{OTHER}" }}\n'
        self.assertTrue(self.check(cargo=cargo))

    def test_a_missing_lock_file_fails(self):
        self.assertTrue(self.check(lock=False))


if __name__ == "__main__":
    unittest.main()
