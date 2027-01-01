#!/usr/bin/env python3
"""Tests for tools/check_pages_workflow.py: the workflow of the repository passes, and each planted defect fails."""
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import check_pages_workflow as cpw  # noqa: E402

GOOD = (ROOT / ".github" / "workflows" / "pages.yml").read_text(encoding="utf-8")
SHA = "0123456789abcdef0123456789abcdef01234567"


class PagesWorkflowTest(unittest.TestCase):
    def problems(self, text):
        return cpw.problems_of(text)

    def changed(self, old, new, count=1):
        self.assertIn(old, GOOD)
        return GOOD.replace(old, new, count)

    def test_the_workflow_of_the_repository_passes(self):
        self.assertEqual(self.problems(GOOD), [])

    def test_a_tag_reference_fails(self):
        text = self.changed("actions/deploy-pages@368f82528645a54fb793d4d04e342629a3f51346", "actions/deploy-pages@v5")
        self.assertTrue(any("full commit SHA" in p for p in self.problems(text)))

    def test_a_short_sha_fails(self):
        text = self.changed("actions/configure-pages@45bfe0192ca1faeb007ade9deae92b16b8254a0d", "actions/configure-pages@45bfe01")
        self.assertTrue(any("full commit SHA" in p for p in self.problems(text)))

    def test_another_sha_of_a_given_action_fails(self):
        text = self.changed("actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce", f"actions/setup-node@{SHA}")
        self.assertTrue(any("given SHA" in p for p in self.problems(text)))

    def test_a_missing_tag_comment_fails(self):
        text = self.changed(" # v5.0.1\n        with:\n          path", "\n        with:\n          path")
        self.assertTrue(any("tag comment" in p for p in self.problems(text)))

    def test_a_secret_fails(self):
        text = self.changed("node-version: 26", "node-version: 26\n          token: ${{ secrets.TOKEN }}")
        self.assertTrue(any("secret" in p for p in self.problems(text)))

    def test_a_token_fails(self):
        text = self.changed("node-version: 26", "node-version: 26\n          token: ${{ github.token }}")
        self.assertTrue(any("token" in p for p in self.problems(text)))

    def test_a_rest_call_in_a_run_step_fails(self):
        text = self.changed("run: pnpm --dir web/app run build:wasm", 'run: gh api -X POST repos/o/r/pages/deployments')
        self.assertTrue(any("API" in p for p in self.problems(text)))

    def test_a_missing_environment_fails(self):
        text = self.changed("    environment:\n      name: github-pages\n      url: ${{ steps.deployment.outputs.page_url }}\n", "")
        self.assertTrue(any("github-pages" in p for p in self.problems(text)))

    def test_a_missing_push_condition_fails(self):
        text = self.changed("    if: github.event_name == 'push' && github.ref == 'refs/heads/main'\n", "")
        self.assertTrue(any("push to main" in p for p in self.problems(text)))

    def test_extra_permissions_fail(self):
        text = self.changed("    permissions:\n      contents: read\n", "    permissions:\n      contents: read\n      packages: write\n")
        self.assertTrue(any("permissions" in p for p in self.problems(text)))
        text = self.changed("      pages: write\n", "      pages: write\n      contents: write\n")
        self.assertTrue(any("permissions" in p for p in self.problems(text)))

    def test_a_permission_at_the_top_level_fails(self):
        text = self.changed("jobs:\n", "permissions:\n  contents: write\n\njobs:\n")
        self.assertTrue(any("top level" in p for p in self.problems(text)))

    def test_another_trigger_fails(self):
        text = self.changed("on:\n  push:\n    branches:\n      - main\n", "on:\n  push:\n    branches:\n      - main\n  pull_request:\n")
        self.assertTrue(any("push to main only" in p for p in self.problems(text)))

    def test_an_old_node_fails(self):
        text = self.changed("node-version: 26", "node-version: 22")
        self.assertTrue(any("Node 26" in p for p in self.problems(text)))

    def test_another_pnpm_version_fails(self):
        text = self.changed("pnpm@12.15.0", "pnpm@12.31.0")
        self.assertTrue(any("pnpm" in p for p in self.problems(text)))


if __name__ == "__main__":
    unittest.main()
