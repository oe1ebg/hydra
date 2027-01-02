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
CHECKOUT = "actions/checkout@d23441a48e516b6c34aea4fa41551a30e30af803 # v6.1.0"


class PagesWorkflowTest(unittest.TestCase):
    def problems(self, text):
        return cpw.problems_of(text)

    def changed(self, old, new, count=1):
        self.assertIn(old, GOOD)
        return GOOD.replace(old, new, count)

    def fails(self, text, word):
        found = self.problems(text)
        self.assertTrue(any(word in p for p in found), f"{word!r} not in {found}")

    def test_the_workflow_of_the_repository_passes(self):
        self.assertEqual(self.problems(GOOD), [])

    # H14.22: actions
    def test_a_tag_reference_fails(self):
        self.fails(self.changed("actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333", "actions/download-artifact@v8"), "full commit SHA")

    def test_a_short_sha_fails(self):
        self.fails(self.changed("actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9", "actions/upload-artifact@cf430e0"), "full commit SHA")

    def test_an_action_outside_actions_fails(self):
        self.fails(self.changed("actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce", f"other/setup-node@{SHA}"), "actions/*")

    def test_a_sha_that_is_not_known_fails(self):
        self.fails(self.changed("actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce", f"actions/setup-node@{SHA}"), "known SHA")

    def test_a_missing_tag_comment_fails(self):
        self.fails(self.changed(" # v7.0.2\n", "\n"), "tag comment")

    def test_the_official_pages_actions_fail(self):
        for name in cpw.PAGES_ACTIONS:
            with self.subTest(name=name):
                text = self.changed("        uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2",
                                    f"        uses: actions/{name}@{SHA} # v1.0.0")
                self.fails(text, "official Pages deploy action")

    def test_an_old_node_fails(self):
        self.fails(self.changed("node-version: 26", "node-version: 22"), "Node 26")

    def test_another_pnpm_version_fails(self):
        self.fails(self.changed("pnpm@12.15.0", "pnpm@12.31.0"), "pnpm")

    # H14.23: permissions and secrets
    def test_a_write_permission_on_the_build_job_fails(self):
        self.fails(self.changed("    permissions:\n      contents: read\n    outputs:", "    permissions:\n      contents: read\n      packages: write\n    outputs:"), "exactly the permissions")

    def test_a_missing_persist_credentials_in_the_build_job_fails(self):
        self.fails(self.changed("          persist-credentials: false\n      - id: probe", "      - id: probe"), "persist-credentials")

    def test_contents_write_outside_the_deploy_job_fails(self):
        self.fails(self.changed("      contents: read\n      pull-requests: write", "      contents: write\n      pull-requests: write"), "exactly the permissions")

    def test_a_deploy_job_with_other_permissions_fails(self):
        self.fails(self.changed("      contents: write\n      pull-requests: write", "      contents: write\n      pull-requests: write\n      pages: write"), "permission")

    def test_a_job_without_permissions_fails(self):
        self.fails(self.changed("    permissions:\n      contents: read\n      pull-requests: write\n    steps:", "    steps:"), "no permissions block")

    def test_pages_write_and_id_token_write_fail(self):
        for perm in ("pages: write", "id-token: write"):
            with self.subTest(perm=perm):
                self.fails(self.changed("      contents: write\n      pull-requests: write", f"      contents: write\n      pull-requests: write\n      {perm}"), perm)

    def test_an_environment_fails(self):
        self.fails(self.changed("    runs-on: ubuntu-22.04\n    permissions:\n      contents: write", "    runs-on: ubuntu-22.04\n    environment: github-pages\n    permissions:\n      contents: write"), "environment")

    def test_a_permission_at_the_top_level_fails(self):
        self.fails(self.changed("jobs:\n", "permissions:\n  contents: write\n\njobs:\n"), "top level")

    def test_pull_request_target_fails(self):
        self.fails(self.changed("  workflow_dispatch:\n", "  workflow_dispatch:\n  pull_request_target:\n"), "pull_request_target")

    def test_a_secret_fails(self):
        self.fails(self.changed("node-version: 26", "node-version: 26\n          token: ${{ secrets.TOKEN }}"), "secret")

    def test_the_token_in_the_build_job_fails(self):
        self.fails(self.changed("          node-version: 26", "          node-version: 26\n          token: ${{ github.token }}"), "job token")

    def test_a_rest_call_in_a_run_step_fails(self):
        self.fails(self.changed("run: pnpm --dir web/app run build:wasm", "run: gh api -X POST repos/o/r/pages/deployments"), "API")

    # H14.26: triggers, conditions, concurrency, workflow_run
    def test_each_missing_or_other_trigger_fails(self):
        for old, new in [
            ("  workflow_dispatch:\n", ""),
            ("  workflow_dispatch:\n", "  workflow_dispatch:\n  issue_comment:\n"),
            ("      - reopened\n", ""),
            ("      - edited\n", ""),
            ("      - main\n", "      - main\n      - dev\n"),
            ("    - cron: '17 3 * * *'\n", ""),
        ]:
            with self.subTest(old=old):
                self.fails(self.changed(old, new), "trigger")

    def test_a_deploy_job_without_the_same_repository_condition_fails(self):
        text = self.changed("(github.event.pull_request.head.repo.full_name == github.repository && github.event.pull_request.user.login != 'dependabot[bot]')) && (github.event_name != 'workflow_run'", "true) && (github.event_name != 'workflow_run'")
        self.fails(text, "this repository")

    def test_a_comment_job_without_the_same_repository_condition_fails(self):
        self.fails(self.changed("github.event_name == 'pull_request' && github.event.pull_request.head.repo.full_name == github.repository && ", "github.event_name == 'pull_request' && "), "this repository")

    def test_a_job_without_the_dependabot_condition_fails(self):
        self.fails(self.changed(" && github.event.pull_request.user.login != 'dependabot[bot]' }}\n    runs-on: ubuntu-22.04\n    permissions:\n      contents: read\n      pull-requests: write", " }}\n    runs-on: ubuntu-22.04\n    permissions:\n      contents: read\n      pull-requests: write"), "Dependabot")

    def test_a_cancelling_concurrency_fails(self):
        self.fails(self.changed("  cancel-in-progress: false\n\njobs:", "  cancel-in-progress: true\n\njobs:"), "cancel-in-progress")

    def test_a_group_from_the_branch_name_fails(self):
        self.fails(self.changed("format('pr-{0}', github.event.pull_request.number)", "format('pr-{0}', github.head_ref)"), "number only")

    def test_a_workflow_run_path_that_downloads_an_artifact_of_the_run_fails(self):
        self.fails(self.changed("          name: site\n          path: ${{ runner.temp }}/artifact", "          name: site\n          run-id: ${{ github.event.workflow_run.id }}\n          path: ${{ runner.temp }}/artifact"), "run-id")
        self.fails(self.changed("        run: exit 1", "        run: echo /actions/runs/1/artifacts"), "artifacts API")

    def test_a_workflow_run_field_other_than_the_tag_fails(self):
        self.fails(self.changed("PAGES_RUN_EVENT: ${{ github.event.workflow_run.event }}", "PAGES_RUN_EVENT: ${{ github.event.workflow_run.head_sha }}"), "head_sha")

    # H14.27: expressions and the number
    def test_an_expression_in_a_run_block_fails(self):
        for expr in ("github.event.pull_request.title", "github.head_ref", "github.event.workflow_run.head_branch"):
            with self.subTest(expr=expr):
                text = self.changed("run: pnpm --dir web/app run build:wasm", "run: echo ${{ %s }}" % expr)
                self.fails(text, "expression in a run block")

    def test_the_same_expression_under_env_passes(self):
        text = self.changed("      - if: steps.probe.outputs.built == 'yes'\n        name: Build the wasm package\n        run: pnpm --dir web/app run build:wasm",
                            "      - if: steps.probe.outputs.built == 'yes'\n        name: Build the wasm package\n        env:\n          TITLE: ${{ github.event.pull_request.title }}\n          BRANCH: ${{ github.head_ref }}\n        run: pnpm --dir web/app run build:wasm")
        self.assertEqual(self.problems(text), [])

    def test_a_number_from_another_source_fails(self):
        self.fails(self.changed("PAGES_PR: ${{ github.event.pull_request.number }}\n          PAGES_MERGED", "PAGES_PR: ${{ github.head_ref }}\n          PAGES_MERGED"), "PAGES_PR")

    # H14.28: the deploy job
    def test_a_deploy_checkout_with_a_ref_of_the_pull_request_fails(self):
        for ref in ("${{ github.event.pull_request.head.sha }}", "${{ github.head_ref }}", "refs/pull/1/merge", "${{ github.sha }}", ""):
            with self.subTest(ref=ref):
                old = "          ref: refs/heads/main\n          persist-credentials: true"
                new = (f"          ref: {ref}\n" if ref else "") + "          persist-credentials: true"
                self.fails(self.changed(old, new), "default branch")

    def test_a_comment_checkout_of_another_ref_fails(self):
        self.fails(self.changed("          ref: refs/heads/main\n          persist-credentials: false\n      - name: Write the comment", "          ref: ${{ github.sha }}\n          persist-credentials: false\n      - name: Write the comment"), "default branch")

    def test_an_installer_in_the_deploy_job_fails(self):
        self.fails(self.changed("        run: exit 1", "        run: npm install"), "installer")

    def test_a_script_outside_the_pages_scripts_in_the_deploy_job_fails(self):
        self.fails(self.changed("        run: exit 1", "        run: python3 artifact/run.py"), "not a Pages script")

    def test_another_action_in_the_deploy_job_fails(self):
        self.fails(self.changed("      - id: probe\n        name: Look for the scripts", f"      - uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0\n      - id: probe\n        name: Look for the scripts"), "only checkout")

    # H14.32: release pages
    def test_a_release_checkout_by_the_bare_name_fails(self):
        self.fails(self.changed("format('refs/tags/{0}', github.event.release.tag_name)", "github.event.release.tag_name"), "refs/tags")

    def test_a_build_step_without_the_guard_fails(self):
        self.fails(self.changed("      - if: steps.probe.outputs.built == 'yes'\n        name: Build the wasm package", "      - name: Build the wasm package"), "without web/app")

    def test_a_build_job_without_the_probe_fails(self):
        self.fails(self.changed("      - id: probe\n        name: Look for the page", "      - id: other\n        name: Look for the page"), "probe")

    # H14.35: the size variable
    def test_the_size_variable_outside_the_deploy_env_fails(self):
        self.fails(self.changed("          PAGES_BUILT: ${{ needs.build.outputs.built }}", "          PAGES_BUILT: ${{ vars.PAGES_SIZE_LIMIT_MB }}"), "repository variable")
        self.fails(self.changed("          ref: refs/heads/main\n          persist-credentials: false\n      - name: Write the comment", "          ref: refs/heads/main\n          persist-credentials: false\n          token: ${{ vars.X }}\n      - name: Write the comment"), "repository variable")

    # H14.30: a force push
    def test_a_bare_force_push_fails(self):
        self.fails(self.changed("        run: exit 1", "        run: git push --force origin HEAD:gh-pages"), "force")
        self.fails(self.changed("        run: exit 1", "        run: git push -f origin HEAD:gh-pages"), "force")

    def test_a_force_with_lease_push_passes(self):
        text = self.changed("        run: exit 1", "        run: git push --force-with-lease=gh-pages:abc origin HEAD:gh-pages")
        self.assertEqual([p for p in self.problems(text) if "force" in p], [])

    def test_a_script_with_a_bare_force_fails(self):
        problems = cpw.script_problems("pages_x.py", 'git(repo, "push", "--force", remote, ref)\n')
        self.assertTrue(problems)
        self.assertEqual(cpw.script_problems("pages_x.py", 'git(repo, "push", "--force-with-lease=gh-pages:abc", remote)\n'), [])

    def test_the_scripts_of_the_repository_have_no_bare_force(self):
        for script in sorted((ROOT / "tools").glob("pages_*.py")):
            self.assertEqual(cpw.script_problems(script.name, script.read_text(encoding="utf-8")), [], script.name)

    def test_an_unreadable_file_fails(self):
        self.fails(GOOD + "\n  bad line here\n", "cannot be read")

    # H14.38: the strict check
    DEPLOY_IF = "    if: ${{ !cancelled() && needs.build.result != 'failure'"
    COMMENT_IF = "    if: ${{ always() && needs.build.result == 'failure'"
    COMMENT_RUN = '            python3 -B tools/pages_comment.py --kind failed --pr "$PAGES_PR"'

    def test_a_container_or_services_key_fails(self):
        for anchor in ("    runs-on: ubuntu-22.04\n    permissions:\n      contents: read\n    outputs:",
                       "    needs: build\n    if: ${{ !cancelled()"):
            for extra, word in (("    container: node:26\n", "container"), ("    services:\n      db:\n        image: x\n", "services")):
                with self.subTest(anchor=anchor, word=word):
                    self.fails(self.changed(anchor, extra + anchor), f"has {word}:")

    def test_a_runner_other_than_ubuntu_22_04_fails(self):
        for tail in ("      contents: read\n    outputs:", "      contents: write", "      contents: read\n      pull-requests: write\n    steps:"):
            with self.subTest(tail=tail):
                self.fails(self.changed("    runs-on: ubuntu-22.04\n    permissions:\n" + tail, "    runs-on: ubuntu-latest\n    permissions:\n" + tail), "runs-on")

    def test_a_job_key_or_step_key_outside_the_known_ones_fails(self):
        self.fails(self.changed("      - id: probe\n        name: Look for the page\n", "      - id: probe\n        shell: bash\n        name: Look for the page\n"), "key shell")
        self.fails(self.changed("    name: build\n", "    name: build\n    timeout-minutes: 5\n"), "key timeout-minutes")
        self.fails(self.changed("    name: comment\n", "    name: comment\n    defaults:\n      run:\n        shell: bash\n"), "key defaults")
        self.fails(self.changed("        name: The site is full\n", "        name: The site is full\n        continue-on-error: true\n"), "key continue-on-error")

    def test_a_changed_deploy_or_comment_condition_fails(self):
        self.fails(self.changed(self.DEPLOY_IF, "    if: ${{ always() || !cancelled() && needs.build.result != 'failure'"), "not the expected text")
        self.fails(self.changed(self.COMMENT_IF, "    if: ${{ always() || always() && needs.build.result == 'failure'"), "not the expected text")
        self.fails(self.changed("github.event.workflow_run.conclusion == 'success')) }}", "github.event.workflow_run.conclusion == 'success' || true)) }}"), "not the expected text")
        self.fails(self.changed("needs.build.result == 'failure' && github.event_name == 'pull_request' &&", "needs.build.result == 'failure' && github.event_name != 'push' &&"), "not the expected text")

    def test_a_checkout_input_other_than_ref_and_persist_credentials_fails(self):
        old = "          ref: refs/heads/main\n          persist-credentials: false\n      - name: Write the comment"
        self.fails(self.changed(old, "          repository: other/x\n" + old), "input repository")
        self.fails(self.changed("          persist-credentials: false\n      - id: probe", "          persist-credentials: false\n          path: x\n      - id: probe"), "input path")

    def test_a_default_branch_by_an_environment_value_fails(self):
        deploy = "          ref: refs/heads/main\n          persist-credentials: true"
        self.fails(self.changed("    permissions:\n      contents: write\n", "    env:\n      my_default_branch: refs/heads/main\n    permissions:\n      contents: write\n")
                   .replace(deploy, "          ref: ${{ env.my_default_branch }}\n          persist-credentials: true"), "default branch")
        comment = "          ref: refs/heads/main\n          persist-credentials: false\n      - name: Write the comment"
        self.fails(self.changed(comment, "          ref: ${{ env.my_default_branch }}\n          persist-credentials: false\n      - name: Write the comment"), "default branch")

    def test_an_env_name_outside_pages_and_the_token_fails(self):
        self.fails(self.changed("          PAGES_BUILT: ${{ needs.build.outputs.built }}", "          PAGES_BUILT: ${{ needs.build.outputs.built }}\n          PYTHONPATH: x"), "env name PYTHONPATH")
        self.fails(self.changed("          PAGES_PR: ${{ github.event.pull_request.number }}\n          GITHUB_TOKEN: ${{ github.token }}\n        run: |\n          if [ -f", "          PAGES_PR: ${{ github.event.pull_request.number }}\n          GITHUB_TOKEN: ${{ github.token }}\n          PYTHONPATH: x\n        run: |\n          if [ -f"), "env name PYTHONPATH")

    def test_an_env_value_of_the_pull_request_title_fails_under_any_name(self):
        self.fails(self.changed("          PAGES_BUILT: ${{ needs.build.outputs.built }}", "          PAGES_BUILT: ${{ needs.build.outputs.built }}\n          PAGES_TITLE: ${{ github.event.pull_request.title }}"), "pull_request.title")
        self.fails(self.changed("          PAGES_PR: ${{ github.event.pull_request.number }}\n          GITHUB_TOKEN: ${{ github.token }}\n        run: |\n          if [ -f", "          PAGES_PR: ${{ github.event.pull_request.number }}\n          GITHUB_TOKEN: ${{ github.token }}\n          PAGES_TITLE: ${{ github.event.pull_request.title }}\n        run: |\n          if [ -f"), "pull_request.title")

    def test_an_env_value_of_the_whole_pull_request_fails(self):
        base = "          PAGES_BUILT: ${{ needs.build.outputs.built }}"
        for expr in ("${{ toJSON(github.event.pull_request) }}", "${{ github.event.pull_request }}", "${{ github.event['pull_request']['title'] }}", "${{ github.event.pull_request['title'] }}"):
            self.fails(self.changed(base, base + "\n          PAGES_TITLE: " + expr), "reads pull_request")

    def test_a_refused_word_in_a_deploy_or_comment_run_block_fails(self):
        for word in ("sh", "bash", "node", "tar", "eval", "source", "git"):
            with self.subTest(word=word):
                self.fails(self.changed("        run: exit 1", f"        run: {word} FILE"), f"word {word} ")
                self.fails(self.changed(self.COMMENT_RUN, f"            {word} FILE"), f"word {word} ")
        self.fails(self.changed("        run: exit 1", "        run: git push origin HEAD:refs/heads/main"), "word git ")
        self.fails(self.changed("        run: exit 1", "        run: /bin/sh FILE"), "word sh ")

    def test_other_words_and_comments_in_a_run_block_do_not_trigger(self):
        text = self.changed("        run: exit 1", "        run: echo github publish GITHUB_OUTPUT site.tar # git sh\n")
        self.assertEqual([p for p in self.problems(text) if "word" in p], [])


if __name__ == "__main__":
    unittest.main()
