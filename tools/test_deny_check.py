"""Tests of tools/deny_check.sh, with a fake `cargo` on the PATH. No real cargo-deny runs."""
import os
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "deny_check.sh"
PINNED = "0.20.2"


def fake_cargo(directory: Path, version, check_exit: int = 0) -> None:
    """A cargo that answers `deny --version` (or fails when version is None) and logs `deny check`."""
    body = f"""#!/bin/sh
if [ "$1" = deny ] && [ "$2" = --version ]; then
  {'echo "cargo-deny ' + version + '"; exit 0' if version else 'exit 101'}
fi
echo "ran: $*" >> "{directory}/calls"
exit {check_exit}
"""
    path = directory / "cargo"
    path.write_text(body)
    path.chmod(path.stat().st_mode | stat.S_IEXEC)


class DenyCheck(unittest.TestCase):
    def run_script(self, version, check_exit=0):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            fake_cargo(tmp, version, check_exit)
            env = dict(os.environ, PATH=f"{tmp}:/usr/bin:/bin")
            result = subprocess.run(["bash", str(SCRIPT), PINNED], env=env, capture_output=True, text=True)
            calls = (tmp / "calls").read_text() if (tmp / "calls").exists() else ""
            return result, calls

    def test_missing_tool_skips_with_note(self):
        result, calls = self.run_script(None)
        self.assertEqual(result.returncode, 0)
        self.assertIn("(skipped:", result.stdout)
        self.assertIn(PINNED, result.stdout)
        self.assertEqual(calls, "")

    def test_matching_version_runs_without_warning(self):
        result, calls = self.run_script(PINNED)
        self.assertEqual(result.returncode, 0)
        self.assertNotIn("warning", result.stdout)
        self.assertIn("deny --locked check", calls)

    def test_other_version_warns_and_still_runs(self):
        result, calls = self.run_script("0.19.0")
        self.assertEqual(result.returncode, 0)
        self.assertIn("(warning:", result.stdout)
        self.assertNotIn("(skipped:", result.stdout)
        self.assertIn("deny --locked check", calls)

    def test_failing_check_exits_non_zero(self):
        result, calls = self.run_script(PINNED, check_exit=1)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("deny --locked check", calls)

    def test_failing_check_exits_non_zero_with_other_version(self):
        result, _ = self.run_script("0.19.0", check_exit=1)
        self.assertNotEqual(result.returncode, 0)


if __name__ == "__main__":
    unittest.main()
