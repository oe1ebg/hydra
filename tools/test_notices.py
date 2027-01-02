#!/usr/bin/env python3
"""Tests for tools/notices.py (synthetic metadata and package folders, no network) and for deny.toml."""
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import notices  # noqa: E402

KIT = "git+https://github.com/oe1ebg/rigpack?rev=abc#abc"
CRATES = "registry+https://github.com/rust-lang/crates.io-index"


class NoticesTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="hydra-notices."))
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.std = self.tmp / "std"
        self.std.mkdir()

    def package(self, name, version="1.0.0", source=CRATES, license="MIT", files=None, folder=None):
        folder = self.tmp / "pkgs" / (folder or f"{name}-{version}")
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "Cargo.toml").write_text(f'[package]\nname = "{name}"\n')
        for fname, text in (files or {}).items():
            (folder / fname).write_bytes(text.encode())
        return {"id": f"{name} {version}", "name": name, "version": version, "source": source, "license": license,
                "manifest_path": str(folder / "Cargo.toml")}

    @staticmethod
    def metadata(packages, edges):
        """edges: {id: [(dep id, kind)]}; kind is None (normal), 'dev' or 'build'."""
        nodes = [{"id": p["id"], "deps": [{"pkg": d, "dep_kinds": [{"kind": k, "target": None}]}
                                          for d, k in edges.get(p["id"], [])]} for p in packages]
        return {"packages": packages, "resolve": {"nodes": nodes}}

    def test_closure_has_normal_dependencies_only(self):
        root = self.package("hydra", source=None)
        a, b, c, d = (self.package(n) for n in ("a", "b", "c", "d"))
        meta = self.metadata([root, a, b, c, d], {
            root["id"]: [(a["id"], None), (b["id"], "dev"), (c["id"], "build")],
            a["id"]: [(d["id"], None)], b["id"]: [(d["id"], None)]})
        names = sorted(p["name"] for p in notices.normal_closure(meta))
        self.assertEqual(names, ["a", "d", "hydra"])

    def test_two_kinds_of_one_dependency_count_as_normal(self):
        root, a = self.package("hydra", source=None), self.package("a")
        meta = self.metadata([root, a], {})
        meta["resolve"]["nodes"][0]["deps"] = [{"pkg": a["id"], "dep_kinds": [{"kind": "dev"}, {"kind": None}]}]
        self.assertEqual(len(notices.normal_closure(meta)), 2)

    def test_union_of_targets_sorted_and_host_free(self):
        root = self.package("hydra", source=None, files={"LICENSE": "root text\n"})
        only_mac, only_linux, both = (self.package(n, files={"LICENSE": f"text of {n}\n"})
                                      for n in ("zeta", "alpha", "mid"))
        mac = self.metadata([root, only_mac, both], {root["id"]: [(only_mac["id"], None), (both["id"], None)]})
        linux = self.metadata([root, only_linux, both], {root["id"]: [(only_linux["id"], None), (both["id"], None)]})
        text = notices.generate([mac, linux], self.std)
        entries = [l for l in text.splitlines() if l in ("alpha 1.0.0", "mid 1.0.0", "zeta 1.0.0", "hydra 1.0.0")]
        self.assertEqual(entries, ["alpha 1.0.0", "hydra 1.0.0", "mid 1.0.0", "zeta 1.0.0"])
        self.assertEqual(text, notices.generate([linux, mac], self.std))
        self.assertNotIn(str(self.tmp), text)
        self.assertNotIn("\r", text)
        self.assertTrue(text.endswith("\n"))

    def test_source_kinds(self):
        root = self.package("hydra", source=None, files={"LICENSE": "x\n"})
        kit = self.package("kit", source=KIT, files={"LICENSE": "x\n"})
        reg = self.package("reg", files={"LICENSE": "x\n"})
        text = notices.generate([self.metadata([root, kit, reg], {root["id"]: [(kit["id"], None), (reg["id"], None)]})],
                                self.std)
        self.assertIn("hydra 1.0.0\n    source:  this workspace", text)
        self.assertIn("kit 1.0.0\n    source:  the rigpack kit (https://github.com/oe1ebg/rigpack)", text)
        self.assertIn("reg 1.0.0\n    source:  crates.io", text)

    def test_texts_come_from_licence_like_files_only(self):
        p = self.package("a", files={"LICENSE-MIT": "mit text\r\n", "COPYING": "copying text\n", "NOTICE.md": "notice\n",
                                     "README.md": "readme\n", "license_check.rs": "fn main() {}\n"})
        root = self.package("hydra", source=None, files={"LICENSE": "r\n"})
        text = notices.generate([self.metadata([root, p], {root["id"]: [(p["id"], None)]})], self.std)
        for wanted in ("mit text\n", "copying text\n", "notice\n"):
            self.assertIn(wanted, text)
        self.assertNotIn("readme", text)
        self.assertNotIn("fn main", text)

    def test_git_package_also_reads_the_checkout_root(self):
        root_dir = self.tmp / "pkgs" / "checkout"
        (root_dir / "crates" / "inner").mkdir(parents=True)
        (root_dir / "Cargo.toml").write_text("[workspace]\nmembers = []\n")
        (root_dir / "LICENSE").write_text("checkout root licence\n")
        (root_dir / "crates" / "inner" / "Cargo.toml").write_text('[package]\nname = "inner"\n')
        inner = {"id": "inner", "name": "inner", "version": "1.0.0", "source": KIT, "license": "MIT",
                 "manifest_path": str(root_dir / "crates" / "inner" / "Cargo.toml")}
        root = self.package("hydra", source=None, files={"LICENSE": "r\n"})
        text = notices.generate([self.metadata([root, inner], {root["id"]: [("inner", None)]})], self.std)
        self.assertIn("checkout root licence\n", text)

    def test_same_text_is_given_once_with_its_users(self):
        root = self.package("hydra", source=None, files={"LICENSE": "r\n"})
        a, b = (self.package(n, files={"LICENSE": "shared text\n"}) for n in ("a", "b"))
        text = notices.generate([self.metadata([root, a, b], {root["id"]: [(a["id"], None), (b["id"], None)]})], self.std)
        self.assertEqual(text.count("shared text\n"), 1)
        self.assertIn("Used by: a 1.0.0, b 1.0.0\n", text)

    def test_fallback_to_the_standard_text(self):
        (self.std / "MIT.txt").write_text("standard MIT text\n")
        root = self.package("hydra", source=None, files={"LICENSE": "r\n"})
        bare = self.package("bare", license="Apache-2.0 OR MIT")
        text = notices.generate([self.metadata([root, bare], {root["id"]: [(bare["id"], None)]})], self.std)
        self.assertIn("standard MIT text\n", text)
        self.assertIn("Used by: bare 1.0.0\n", text)

    def test_fails_with_the_crate_name_when_no_text_exists(self):
        root = self.package("hydra", source=None, files={"LICENSE": "r\n"})
        bare = self.package("bare-crate", version="2.3.4", license="Zlib")
        meta = self.metadata([root, bare], {root["id"]: [(bare["id"], None)]})
        with self.assertRaises(notices.NoticesError) as ctx:
            notices.generate([meta], self.std)
        self.assertIn("bare-crate 2.3.4", str(ctx.exception))

    def test_license_ids(self):
        self.assertEqual(notices.license_ids("(MIT OR Apache-2.0) AND Unicode-3.0"), ["MIT", "Apache-2.0", "Unicode-3.0"])
        self.assertEqual(notices.license_ids("MIT/Apache-2.0"), ["MIT", "Apache-2.0"])
        self.assertEqual(notices.license_ids("Apache-2.0 WITH LLVM-exception"), ["Apache-2.0", "LLVM-exception"])

    def test_tree_coverage(self):
        tree = ("hydra v0.1.0-rc.1 (/x/product)\nserde v1.0.1\n├── ignored\nserde_derive v1.0.1 (proc-macro)\n"
                "serde v1.0.1 (*)\n")
        crates = notices.parse_tree(tree)
        self.assertEqual(crates, [("hydra", "0.1.0-rc.1"), ("serde", "1.0.1"), ("serde_derive", "1.0.1")])
        self.assertEqual(notices.missing_from("hydra 0.1.0-rc.1\nserde 1.0.1\n", crates), [("serde_derive", "1.0.1")])
        self.assertEqual(notices.missing_from("hydra 0.1.0-rc.1\nserde 1.0.1\nserde_derive 1.0.1\nmore 2.0.0\n", crates), [])

    def test_the_tracked_file_names_every_crate_of_the_tree(self):
        tracked = (ROOT / "THIRD-PARTY-NOTICES.txt").read_text()
        self.assertEqual(notices.missing_from(tracked, notices.tree_crates()), [])


def deny_available():
    try:
        return subprocess.run(["cargo", "deny", "--version"], capture_output=True).returncode == 0
    except OSError:
        return False


@unittest.skipUnless(deny_available(), "cargo-deny is not installed")
class DenyLicenceTest(unittest.TestCase):
    """`cargo deny check licenses` with deny.toml, and with a copy from which one used licence is removed."""

    def run_deny(self, config):
        return subprocess.run(["cargo", "deny", "--locked", "--manifest-path", str(ROOT / "Cargo.toml"),
                               "--config", str(config), "check", "licenses"], cwd=ROOT, capture_output=True, text=True)

    def test_committed_list_passes_and_a_missing_licence_fails(self):
        self.assertEqual(self.run_deny(ROOT / "deny.toml").returncode, 0)
        tmp = Path(tempfile.mkdtemp(prefix="hydra-deny."))
        self.addCleanup(shutil.rmtree, tmp, True)
        text = (ROOT / "deny.toml").read_text()
        self.assertIn('    "Apache-2.0",\n', text)
        config = tmp / "deny.toml"
        config.write_text(text.replace('    "Apache-2.0",\n', "", 1))
        run = self.run_deny(config)
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("Apache-2.0", run.stderr)

    def test_unknown_sources_are_refused(self):
        text = (ROOT / "deny.toml").read_text()
        self.assertIn('unknown-git = "deny"', text)
        self.assertIn('unknown-registry = "deny"', text)
        self.assertIn('allow-git = ["https://github.com/oe1ebg/rigpack"]', text)
        self.assertIn('allow-registry = ["https://github.com/rust-lang/crates.io-index"]', text)

    def test_every_exception_has_a_comment(self):
        lines = (ROOT / "deny.toml").read_text().splitlines()
        for i, line in enumerate(lines):
            if line.strip().startswith(("[[licenses.clarify]]", "[[licenses.exceptions]]")) or \
                    line.strip().startswith('"MPL-2.0"'):
                self.assertTrue(lines[i - 1].strip().startswith("#"), line)


if __name__ == "__main__":
    unittest.main()
