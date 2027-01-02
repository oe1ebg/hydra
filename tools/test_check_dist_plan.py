#!/usr/bin/env python3
"""Tests for tools/check_dist_plan.py."""
import contextlib
import io
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import check_dist_plan as cdp  # noqa: E402


class DistPlanTest(unittest.TestCase):
    @staticmethod
    def plan(archives=None, installers=("hydra-radio.rb",), tag="v1.0.0", extra=()):
        archives = [f"hydra-{t}.tar.xz" for t in cdp.TARGETS] if archives is None else archives
        assets = [{"name": "hydra", "kind": "executable"}, {"name": cdp.RULE_FILE, "kind": "unknown"},
                  {"name": cdp.NOTICES_FILE, "kind": "unknown"}]
        artifacts = {n: {"kind": "executable-zip", "assets": list(assets)} for n in archives}
        artifacts.update({n: {"kind": "installer"} for n in installers})
        artifacts.update({f"{n}.sha256": {"kind": "checksum"} for n in archives})
        artifacts.update(dict(extra))
        return {"announcement_tag": tag, "artifacts": artifacts}

    def run_main(self, text, *args):
        err = io.StringIO()
        with contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()):
            code = cdp.main(list(args), stdin=io.StringIO(text))
        return code, err.getvalue()

    def test_right_plan_passes(self):
        self.assertEqual(self.run_main(json.dumps(self.plan()))[0], 0)
        self.assertEqual(self.run_main(json.dumps(self.plan()), "--tag", "v1.0.0")[0], 0)

    def test_missing_archive(self):
        archives = [f"hydra-{t}.tar.xz" for t in cdp.TARGETS][1:]
        code, err = self.run_main(json.dumps(self.plan(archives=archives)))
        self.assertEqual(code, 1)
        self.assertIn("hydra-aarch64-apple-darwin.tar.xz", err)

    def test_extra_archive_or_installer(self):
        archives = [f"hydra-{t}.tar.xz" for t in cdp.TARGETS] + ["hydra-x86_64-pc-windows-msvc.zip"]
        code, err = self.run_main(json.dumps(self.plan(archives=archives)))
        self.assertEqual(code, 1)
        self.assertIn("windows", err)
        code, err = self.run_main(json.dumps(self.plan(installers=("hydra-radio.rb", "hydra-installer.sh"))))
        self.assertEqual(code, 1)
        self.assertIn("hydra-installer.sh", err)

    def test_archive_without_the_rule_file(self):
        plan = self.plan()
        name = f"hydra-{cdp.TARGETS[0]}.tar.xz"
        plan["artifacts"][name]["assets"] = [{"name": "hydra", "kind": "executable"},
                                             {"name": cdp.NOTICES_FILE, "kind": "unknown"}]
        code, err = self.run_main(json.dumps(plan))
        self.assertEqual(code, 1)
        self.assertIn(name, err)
        self.assertIn(cdp.RULE_FILE, err)
        del plan["artifacts"][name]["assets"]
        self.assertEqual(self.run_main(json.dumps(plan))[0], 1)

    def test_archive_without_the_notices_file(self):
        plan = self.plan()
        name = f"hydra-{cdp.TARGETS[1]}.tar.xz"
        plan["artifacts"][name]["assets"] = [{"name": "hydra", "kind": "executable"},
                                             {"name": cdp.RULE_FILE, "kind": "unknown"}]
        code, err = self.run_main(json.dumps(plan))
        self.assertEqual(code, 1)
        self.assertIn(name, err)
        self.assertIn(cdp.NOTICES_FILE, err)
        other = f"hydra-{cdp.TARGETS[0]}.tar.xz"
        self.assertNotIn(other, err)

    def test_plan_with_rule_and_notices_in_each_archive_passes(self):
        plan = self.plan()
        for name in (f"hydra-{t}.tar.xz" for t in cdp.TARGETS):
            names = {a["name"] for a in plan["artifacts"][name]["assets"]}
            self.assertLessEqual({cdp.RULE_FILE, cdp.NOTICES_FILE}, names)
        self.assertEqual(self.run_main(json.dumps(plan))[0], 0)

    def test_missing_formula(self):
        code, err = self.run_main(json.dumps(self.plan(installers=())))
        self.assertEqual(code, 1)
        self.assertIn("hydra-radio.rb", err)

    def test_other_tag(self):
        code, err = self.run_main(json.dumps(self.plan(tag="v2.0.0")), "--tag", "v1.0.0")
        self.assertEqual(code, 1)
        self.assertIn("v2.0.0", err)

    def test_not_json_or_no_artifacts(self):
        self.assertEqual(self.run_main("not json")[0], 1)
        self.assertEqual(self.run_main("")[0], 1)
        self.assertEqual(self.run_main("{}")[0], 1)
        self.assertEqual(self.run_main('{"artifacts": {}}')[0], 1)
        self.assertEqual(self.run_main("[]")[0], 1)

    def test_ci_script_checks_the_plan_and_not_generate(self):
        ci = (ROOT / "tools" / "ci.sh").read_text()
        self.assertIn("check_dist_plan.py", ci)
        self.assertNotIn("dist generate", ci)

    def test_dist_config_includes_the_notices_file(self):
        self.assertIn(f'"{cdp.NOTICES_FILE}"', (ROOT / "dist-workspace.toml").read_text())


if __name__ == "__main__":
    unittest.main()
