#!/usr/bin/env python3
"""Tests for tools/check_release_workflow.py and .github/scripts/verify-release-tag.sh."""
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import check_release_workflow as crw  # noqa: E402

VERIFY = ROOT / ".github" / "scripts" / "verify-release-tag.sh"
SHA = "d23441a48e516b6c34aea4fa41551a30e30af803"


def workflow_dir():
    """The folder that holds the committed workflow files."""
    return crw.find_workflows(ROOT, None)


class CheckerTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="hydra-relwf."))
        self.addCleanup(shutil.rmtree, self.tmp, True)
        shutil.copy(ROOT / "dist-workspace.toml", self.tmp / "dist-workspace.toml")
        self.wf = self.tmp / "release-staging"
        self.wf.mkdir()
        for name in ("release.yml", "formula.yml"):
            shutil.copy(workflow_dir() / name, self.wf / name)

    def edit(self, name, old, new, count=1):
        path = self.wf / name
        text = path.read_text()
        self.assertIn(old, text)
        path.write_text(text.replace(old, new, count))

    def errors(self):
        errs = []
        crw.check_dist_config(self.tmp, errs)
        for name, kind in (("release.yml", "release"), ("formula.yml", "formula")):
            crw.check_workflow_file(self.wf / name, kind, errs)
        return errs

    def assertFails(self, needle):
        errs = self.errors()
        self.assertTrue(any(needle in e for e in errs), f"{needle!r} not in {errs}")

    def test_committed_files_pass(self):
        self.assertEqual(self.errors(), [])
        self.assertEqual(crw.main([]), 0)

    def test_pull_request_trigger(self):
        self.edit("release.yml", "on:\n  push:", "on:\n  pull_request:\n  push:")
        self.assertFails("pull_request")

    def test_branch_trigger(self):
        self.edit("release.yml", "    tags:", "    branches:\n      - main\n    tags:")
        self.assertFails("branch trigger")

    def test_tag_trigger_not_a_version(self):
        self.edit("release.yml", "'v[0-9]+.[0-9]+.[0-9]+*'", "'**'")
        self.assertFails("not a version pattern")

    def test_uses_with_tag_branch_or_short_sha(self):
        for ref in ("v6", "main", "d23441a"):
            with self.subTest(ref=ref):
                self.setUp()
                self.edit("release.yml", f"actions/checkout@{SHA}", f"actions/checkout@{ref}")
                self.assertFails("40-character")

    def test_top_level_permissions(self):
        self.edit("release.yml", "on:\n", "permissions:\n  contents: read\n\non:\n")
        self.assertFails("top level")

    def test_contents_write_in_other_job(self):
        self.edit("release.yml", "    permissions:\n      contents: read\n    strategy:",
                  "    permissions:\n      contents: write\n    strategy:")
        self.assertFails("contents: write in job build")

    def test_id_token_outside_attest(self):
        self.edit("release.yml", "    permissions:\n      contents: write\n",
                  "    permissions:\n      contents: write\n      id-token: write\n")
        self.assertFails("id-token: write in job draft-release")

    def test_attestations_outside_attest(self):
        self.edit("formula.yml", "      contents: read\n", "      contents: read\n      attestations: write\n")
        self.assertFails("attestations: write in job formula")

    def test_missing_gate(self):
        self.edit("release.yml", "\n  gate:\n", "\n  other:\n")
        self.assertFails("the job `gate` is missing")

    def test_build_without_gate(self):
        self.edit("release.yml", "    needs: [gate]\n", "")
        self.assertFails("job build does not need the gate job")

    def test_draft_step_without_draft_flag(self):
        self.edit("release.yml", "--draft --verify-tag", "--verify-tag")
        self.assertFails("--draft and --verify-tag")

    def test_draft_step_without_verify_tag(self):
        self.edit("release.yml", "--draft --verify-tag", "--draft")
        self.assertFails("--draft and --verify-tag")

    def test_missing_attestation_step(self):
        self.edit("release.yml", "uses: actions/attest@", "uses: actions/other@")
        self.assertFails("no attestation step")

    def test_wrong_checksum_name(self):
        text = (self.wf / "release.yml").read_text().replace("SHA256SUMS", "SUMS")
        (self.wf / "release.yml").write_text(text)
        self.assertFails("SHA256SUMS")

    def test_forbidden_steps(self):
        for step in ("gh release edit v1 --draft=false", "git tag v1", "git push origin v1", "dist host --steps=release"):
            with self.subTest(step=step):
                self.setUp()
                self.edit("release.yml", "run: tools/ci.sh", f"run: tools/ci.sh\n      - run: {step}")
                self.assertTrue(self.errors())

    def test_arm_runner_missing(self):
        self.edit("release.yml", "ubuntu-22.04-arm", "ubuntu-22.04")
        self.assertFails("native ARM")

    def test_tap_secret_outside_formula(self):
        self.edit("release.yml", "env:\n  DIST_VERSION", "env:\n  X: ${{ secrets.HOMEBREW_TAP_TOKEN }}\n  DIST_VERSION")
        self.assertFails("tap secret")

    def test_formula_on_tag_push(self):
        self.edit("formula.yml", "  release:\n    types: [published]", "  push:\n    tags: ['v[0-9]+.[0-9]+.[0-9]+*']")
        self.assertFails("only trigger must be `release`")

    def test_formula_missing_secret_message(self):
        self.edit("formula.yml", "The owner creates it", "Create it")
        self.assertFails("missing-secret message")

    def test_dist_config_targets_and_installers(self):
        path = self.tmp / "dist-workspace.toml"
        text = path.read_text()
        path.write_text(text.replace('"x86_64-unknown-linux-gnu"]', '"x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]'))
        self.assertFails("targets must be exactly")
        path.write_text(text.replace('installers = ["homebrew"]', 'installers = ["shell", "homebrew"]'))
        self.assertFails("installers")

    def test_dist_config_short_action_sha(self):
        path = self.tmp / "dist-workspace.toml"
        path.write_text(path.read_text().replace(SHA, "d23441a"))
        self.assertFails("40-character")

    def test_dist_version_must_match(self):
        path = self.tmp / "dist-workspace.toml"
        path.write_text(path.read_text().replace('cargo-dist-version = "0.34.0"', 'cargo-dist-version = "0.99.0"'))
        errs = []
        version = crw.check_dist_config(self.tmp, errs)
        self.assertEqual(version, "0.99.0")
        self.assertIn('DIST_VERSION: "0.99.0"', 'DIST_VERSION: "0.99.0"')
        self.assertNotIn('DIST_VERSION: "0.99.0"', (self.wf / "release.yml").read_text())

    def test_staged_folder_is_used(self):
        root = self.tmp
        self.assertEqual(crw.find_workflows(root, None), root / "release-staging")
        (root / ".github" / "workflows").mkdir(parents=True)
        shutil.copy(self.wf / "release.yml", root / ".github" / "workflows" / "release.yml")
        self.assertEqual(crw.find_workflows(root, None), root / ".github" / "workflows")


def run(cmd, cwd, check=True):
    return subprocess.run(cmd, cwd=cwd, check=check, capture_output=True, text=True)


@unittest.skipUnless(shutil.which("ssh-keygen") and shutil.which("git"), "ssh-keygen or git is missing")
class VerifyTagTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="hydra-tag."))
        self.addCleanup(shutil.rmtree, self.tmp, True)
        for name in ("owner", "other"):
            run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", name, "-f", str(self.tmp / name)], self.tmp)
        self.repo = self.tmp / "repo"
        self.repo.mkdir()
        self.git("init", "-q")
        self.git("config", "user.name", "Test")
        self.git("config", "user.email", "test@example.invalid")
        self.git("config", "gpg.format", "ssh")
        self.git("config", "commit.gpgsign", "false")
        self.git("commit", "-q", "--allow-empty", "-m", "x")
        self.keys = self.repo / ".github"
        self.keys.mkdir()
        pub = (self.tmp / "owner.pub").read_text().split()
        (self.keys / "allowed_signers").write_text(f'owner namespaces="git" {pub[0]} {pub[1]}\n')

    def git(self, *args):
        return run(["git", *args], self.repo)

    def sign_with(self, key):
        self.git("config", "user.signingkey", str(self.tmp / f"{key}.pub"))

    def verify(self, tag):
        return run([str(VERIFY), tag], self.repo, check=False)

    def test_signed_tag_passes(self):
        self.sign_with("owner")
        self.git("tag", "-s", "-m", "t", "v1.0.0")
        r = self.verify("v1.0.0")
        self.assertEqual(r.returncode, 0, r.stderr)

    def test_tag_signed_with_other_key(self):
        self.sign_with("other")
        self.git("tag", "-s", "-m", "t", "v1.0.0")
        r = self.verify("v1.0.0")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("not signed with the key", r.stderr)

    def test_unsigned_tag(self):
        self.git("tag", "-a", "-m", "t", "v1.0.0")
        r = self.verify("v1.0.0")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("not signed", r.stderr)

    def test_lightweight_tag(self):
        self.git("tag", "v1.0.0")
        r = self.verify("v1.0.0")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("lightweight", r.stderr)

    def test_missing_or_empty_key_file(self):
        self.sign_with("owner")
        self.git("tag", "-s", "-m", "t", "v1.0.0")
        (self.keys / "allowed_signers").write_text("\n")
        r = self.verify("v1.0.0")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn(".github/allowed_signers", r.stderr)
        self.assertIn("owner adds it", r.stderr)
        (self.keys / "allowed_signers").unlink()
        r = self.verify("v1.0.0")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("missing or empty", r.stderr)


if __name__ == "__main__":
    unittest.main()
