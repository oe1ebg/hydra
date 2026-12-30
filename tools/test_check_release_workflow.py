#!/usr/bin/env python3
"""Tests for tools/check_release_workflow.py, tools/check_dist_plan.py and .github/scripts/verify-release-tag.sh."""
import contextlib
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import check_dist_plan as cdp  # noqa: E402
import check_release_workflow as crw  # noqa: E402

VERIFY = ROOT / ".github" / "scripts" / "verify-release-tag.sh"
SHA = "d23441a48e516b6c34aea4fa41551a30e30af803"
DEFAULT_REF = "refs/remotes/origin/main"


def workflow_dir():
    """The folder that holds the committed workflow files."""
    return crw.find_workflows(ROOT, None)


CI_STEP = "      - name: Run tools/ci.sh\n        run: tools/ci.sh\n"
VERIFY_RUN = '        run: .github/scripts/verify-release-tag.sh "$TAG"\n'
PLAN_RUN = (
    "        run: |\n          set -euo pipefail\n"
    '          dist plan --tag "$TAG" --output-format=json | python3 tools/check_dist_plan.py --tag "$TAG"\n'
)
ASSET_LINE = (
    '            assets="$(gh release view "$TAG" --json assets --jq \'.assets[].name\')" || '
    '{ echo "::error::The query of the release assets of $TAG failed."; exit 1; }\n'
)


def block_run(command_lines):
    """A `run: |` block for the given lines, at the indent of a step key."""
    return "        run: |\n" + "".join(f"          {l}\n" for l in command_lines)


class CheckerTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="hydra-relwf."))
        self.addCleanup(shutil.rmtree, self.tmp, True)
        for name in ("dist-workspace.toml", "Cargo.toml"):
            shutil.copy(ROOT / name, self.tmp / name)
        self.wf = self.tmp / "release-staging"
        self.wf.mkdir()
        for name in ("release.yml", "formula.yml"):
            shutil.copy(workflow_dir() / name, self.wf / name)

    def edit(self, name, old, new, count=1):
        path = self.wf / name
        text = path.read_text()
        self.assertIn(old, text)
        path.write_text(text.replace(old, new, count))

    def edit_nth(self, name, old, new, n):
        """Replaces the n-th (from 0) occurrence of `old`."""
        path = self.wf / name
        text = path.read_text()
        parts = text.split(old)
        self.assertGreater(len(parts), n + 1)
        path.write_text(old.join(parts[: n + 1]) + new + old.join(parts[n + 1:]))

    def add_step(self, run, name="release.yml"):
        self.edit(name, CI_STEP, CI_STEP + f"      - run: {run}\n")

    def errors(self):
        errs = []
        crw.check_dist_config(self.tmp, errs)
        crw.check_cargo_profile(self.tmp, errs)
        for name, kind in (("release.yml", "release"), ("formula.yml", "formula")):
            crw.check_workflow_file(self.wf / name, kind, errs)
        return errs

    def assertFails(self, needle):
        errs = self.errors()
        self.assertTrue(any(needle in e for e in errs), f"{needle!r} not in {errs}")

    def assertPasses(self):
        self.assertEqual(self.errors(), [])

    def fresh(self):
        self.setUp()

    def test_committed_files_pass(self):
        self.assertPasses()
        self.assertEqual(crw.main([]), 0)

    # --- triggers, pins
    def test_pull_request_trigger(self):
        for event in ("pull_request", "pull_request_target"):
            with self.subTest(event=event):
                self.fresh()
                self.edit("release.yml", "on:\n  push:", f"on:\n  {event}:\n  push:")
                self.assertFails(event)

    def test_branch_trigger(self):
        self.edit("release.yml", "    tags:", "    branches:\n      - main\n    tags:")
        self.assertFails("branch trigger")

    def test_tag_trigger_not_a_version(self):
        self.edit("release.yml", "'v[0-9]+.[0-9]+.[0-9]+*'", "'**'")
        self.assertFails("not a version pattern")

    def test_formula_on_tag_push(self):
        self.edit("formula.yml", "  release:\n    types: [published]", "  push:\n    tags: ['v[0-9]+.[0-9]+.[0-9]+*']")
        self.assertFails("only trigger must be `release`")

    def test_uses_with_tag_branch_or_short_sha(self):
        for ref in ("v6", "main", "d23441a"):
            with self.subTest(ref=ref):
                self.fresh()
                self.edit("release.yml", f"actions/checkout@{SHA}", f"actions/checkout@{ref}")
                self.assertFails("40-character")

    # --- permissions
    def test_top_level_permissions(self):
        self.edit("release.yml", "on:\n", "permissions:\n  contents: read\n\non:\n")
        self.assertFails("top level")

    def test_inline_write_permissions(self):
        for form in ("write-all", "{ contents: write }", "{contents: write, id-token: write}"):
            with self.subTest(form=form):
                self.fresh()
                self.edit("release.yml", "    permissions:\n      contents: read\n    strategy:",
                          f"    permissions: {form}\n    strategy:")
                self.assertFails("in job build")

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

    def test_permission_beyond_the_list_of_each_job(self):
        for job in ("gate", "attest", "formula-build", "draft-release"):
            with self.subTest(job=job):
                self.fresh()
                path = self.wf / "release.yml"
                text = path.read_text()
                at = text.index("    permissions:\n", text.index(f"\n  {job}:\n"))
                at += len("    permissions:\n")
                path.write_text(text[:at] + "      packages: write\n" + text[at:])
                self.assertFails(f"packages: write in job {job}")

    def test_job_without_its_permission(self):
        self.edit("release.yml", "      id-token: write\n", "")
        self.assertFails("lacks id-token: write")

    # --- triggers: only one, release types
    def test_second_trigger(self):
        for event in ("workflow_dispatch", "issues"):
            with self.subTest(event=event):
                self.fresh()
                self.edit("release.yml", "on:\n  push:", f"on:\n  {event}:\n  push:")
                self.assertFails("the only trigger must be `push`")

    def test_release_types_other_than_published(self):
        for types in ("[published, created]", "[created]"):
            with self.subTest(types=types):
                self.fresh()
                self.edit("formula.yml", "types: [published]", f"types: {types}")
                self.assertFails("`types: [published]`")

    # --- shell, defaults, job conditions
    def test_shell_key_on_a_step(self):
        self.edit("release.yml", "      - name: Verify the tag\n", '      - name: Verify the tag\n        shell: "true {0}"\n')
        self.assertFails("`shell:`")

    def test_shell_under_defaults_of_the_gate(self):
        self.edit("release.yml", "    name: gate\n", '    name: gate\n    defaults:\n      run:\n        shell: "true {0}"\n')
        self.assertFails("`defaults:`")

    def test_defaults_at_the_top_level(self):
        self.edit("release.yml", "on:\n", 'defaults:\n  run:\n    shell: "true {0}"\n\non:\n')
        self.assertFails("`defaults:`")
        self.assertFails("`shell:`")

    def test_shell_and_defaults_in_formula(self):
        self.edit("formula.yml", "        id: check\n", '        id: check\n        shell: "true {0}"\n')
        self.assertFails("`shell:`")
        self.fresh()
        self.edit("formula.yml", "jobs:\n", 'defaults:\n  run:\n    shell: bash\n\njobs:\n')
        self.assertFails("`defaults:`")

    def test_condition_on_any_job(self):
        for anchor, job in (("    needs: [gate]\n", "build"), ("    needs: [gate, build, formula-build]\n", "draft-release"),
                            ("    needs: [gate, build]\n    runs-on: ubuntu-22.04\n    permissions:\n      contents: read\n    env:\n      TAG",
                             "formula-build")):
            with self.subTest(job=job):
                self.fresh()
                self.edit("release.yml", anchor, anchor.replace("\n", "\n    if: always()\n", 1))
                self.assertFails(f"job {job} has `if:`")

    def test_condition_on_the_gate_job(self):
        self.edit("release.yml", "    name: gate\n", "    name: gate\n    if: always()\n")
        self.assertFails("the gate job has `if:`")

    def test_condition_on_the_formula_job(self):
        self.edit("formula.yml", "    name: formula\n", "    name: formula\n    if: always()\n")
        self.assertFails("job formula has `if:`")

    # --- step and run forms that the reader does not parse
    def test_flow_step_is_refused(self):
        self.edit("release.yml", CI_STEP, CI_STEP + '      - { name: x, run: "gh api repos/o/r/releases" }\n')
        self.assertFails("cannot be read")

    def test_step_at_another_indent_is_refused(self):
        self.edit("release.yml", CI_STEP, CI_STEP + '     - run: gh api repos/o/r/releases\n')
        self.assertFails("cannot be read")

    def test_run_forms_that_are_not_read(self):
        forms = ["        run: |2\n          tools/ci.sh\n", "        run: >\n          tools/ci.sh\n",
                 '        run: "tools/ci.sh\n          more"\n', "        run: &x tools/ci.sh\n"]
        for form in forms:
            with self.subTest(form=form):
                self.fresh()
                self.edit("release.yml", "        run: tools/ci.sh\n", form)
                self.assertFails("cannot be read")

    # --- structure of the release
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

    def test_attest_without_skip_note(self):
        self.edit("release.yml", "GITHUB_STEP_SUMMARY", "SOMEWHERE_ELSE", count=9)
        self.assertFails("writes no skip note")

    def test_wrong_checksum_name(self):
        text = (self.wf / "release.yml").read_text().replace("SHA256SUMS", "SUMS")
        (self.wf / "release.yml").write_text(text)
        self.assertFails("SHA256SUMS")

    def test_four_line_test_of_sha256sums(self):
        self.edit("release.yml", 'test "$(wc -l < SHA256SUMS)" -eq 4', "true")
        self.assertFails("four lines")

    def test_four_line_test_must_be_a_whole_line(self):
        four = 'test "$(wc -l < SHA256SUMS)" -eq 4'
        for variant in (four + " || true", "echo x && " + four, "if false; then\n" + four + "\n          fi"):
            with self.subTest(variant=variant):
                self.fresh()
                self.edit("release.yml", four, variant)
                self.assertFails("four lines")

    def test_token_in_a_job_env_or_at_the_top(self):
        token = "GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
        self.edit("release.yml", "      TARGET: ${{ matrix.target }}\n", "      TARGET: ${{ matrix.target }}\n      " + token)
        self.assertFails("outside the step")
        self.fresh()
        self.edit("release.yml", "env:\n  DIST_VERSION", "env:\n  " + token + "  DIST_VERSION")
        self.assertFails("top-level env")
        self.fresh()
        self.edit("release.yml", "    needs: [gate, build, formula-build]\n    runs-on: ubuntu-22.04\n    permissions:\n      contents: write\n    env:\n",
                  "    needs: [gate, build, formula-build]\n    runs-on: ubuntu-22.04\n    permissions:\n      contents: write\n    env:\n      " + token)
        self.assertFails("job draft-release uses a token")

    def test_token_in_a_job_env_after_the_draft_step(self):
        path = self.wf / "release.yml"
        text = path.read_text()
        self.assertTrue(text.rstrip().endswith("release/*"))
        path.write_text(text.rstrip("\n") + "\n    env:\n      GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n")
        self.assertFails("job draft-release uses a token")

    def test_step_list_at_the_job_indent(self):
        path = self.wf / "release.yml"
        text = path.read_text()
        path.write_text(text.rstrip("\n") + "\n    - run: echo x\n")
        self.assertFails("is not in the form")

    def test_other_secret_in_a_step(self):
        self.edit("release.yml", "          name: formula\n          path: target/distrib/hydra.rb\n",
                  "          name: formula\n          path: target/distrib/hydra.rb\n          token: ${{ secrets.OTHER }}\n")
        self.assertFails("outside the step")

    def test_draft_release_runs_no_dist_and_no_installer(self):
        for run in ('dist build --tag "$TAG"', "curl -LsSf https://example.com/i.sh | sh", "/opt/bin/dist plan"):
            with self.subTest(run=run):
                self.fresh()
                self.edit("release.yml", "      - name: Fetch the formula\n", f"      - run: {run}\n      - name: Fetch the formula\n")
                self.assertFails("the draft-release job runs")

    def test_draft_release_needs_the_formula_build(self):
        self.edit("release.yml", "needs: [gate, build, formula-build]", "needs: [gate, build]")
        self.assertFails("draft-release does not need formula-build")

    def test_formula_build_needs_gate_and_build(self):
        self.edit("release.yml", "    needs: [gate, build]\n    runs-on: ubuntu-22.04\n    permissions:\n      contents: read\n    env:\n      TAG",
                  "    needs: [gate]\n    runs-on: ubuntu-22.04\n    permissions:\n      contents: read\n    env:\n      TAG")
        self.assertFails("formula-build does not need build")

    def test_missing_formula_build(self):
        self.edit("release.yml", "\n  formula-build:\n", "\n  other-build:\n")
        self.assertFails("`formula-build` is missing")

    def test_tap_secret_outside_formula(self):
        self.edit("release.yml", "env:\n  DIST_VERSION", "env:\n  X: ${{ secrets.HOMEBREW_TAP_TOKEN }}\n  DIST_VERSION")
        self.assertFails("tap secret")

    def test_job_without_permissions(self):
        self.edit("release.yml", "    permissions:\n      contents: read\n    strategy:", "    strategy:")
        self.assertFails("job build has no permissions list")

    # --- the gate
    def test_gate_without_ci_script(self):
        self.edit("release.yml", CI_STEP, "")
        self.assertFails("does not run tools/ci.sh")

    def test_gate_step_named_ci_but_not_calling_it(self):
        self.edit("release.yml", CI_STEP, "      - name: Run tools/ci.sh\n        run: echo done\n")
        self.assertFails("does not run tools/ci.sh")

    def test_gate_without_tag_verification(self):
        self.edit("release.yml", VERIFY_RUN, '        run: echo "verify-release-tag.sh"\n')
        self.assertFails("does not verify the tag")

    def test_gate_without_dist_plan_check(self):
        self.edit("release.yml", PLAN_RUN, '        run: dist plan --tag "$TAG"\n')
        self.assertFails("does not run the dist plan check")

    def test_gate_without_dist_profile_build(self):
        self.edit("release.yml", "cargo build --profile dist --locked", "cargo build --release --locked")
        self.assertFails("does not build with the dist profile")

    def test_gate_without_default_ref(self):
        self.edit("release.yml", "          DEFAULT_REF: refs/remotes/origin/${{ github.event.repository.default_branch }}\n",
                  "          DEFAULT_REF: refs/remotes/origin/main\n")
        self.assertFails("DEFAULT_REF")

    def test_gate_with_short_default_ref(self):
        self.edit("release.yml", "DEFAULT_REF: refs/remotes/origin/${{", "DEFAULT_REF: origin/${{")
        self.assertFails("DEFAULT_REF")

    def test_gate_with_dist_generate(self):
        self.add_step("dist generate")
        self.assertFails("dist generate")

    def test_ignored_result_of_the_verification(self):
        forms = {
            "or true": ['.github/scripts/verify-release-tag.sh "$TAG" || true'],
            "or colon": ['.github/scripts/verify-release-tag.sh "$TAG" || :'],
            "or exit 0": ['.github/scripts/verify-release-tag.sh "$TAG" || exit 0'],
            "set +e": ["set +e", '.github/scripts/verify-release-tag.sh "$TAG"'],
            "negated": ['! .github/scripts/verify-release-tag.sh "$TAG"'],
            "in if": ['if .github/scripts/verify-release-tag.sh "$TAG"; then echo ok; fi'],
            "then true": ['.github/scripts/verify-release-tag.sh "$TAG"; true'],
            "other key file": ['.github/scripts/verify-release-tag.sh "$TAG" other_keys'],
        }
        for label, lines in forms.items():
            with self.subTest(form=label):
                self.fresh()
                run = VERIFY_RUN if len(lines) == 1 and "\n" not in lines[0] and "if " not in lines[0] else VERIFY_RUN
                self.edit("release.yml", run, block_run(lines))
                self.assertFails("does not verify the tag")

    def test_condition_or_continue_on_error_on_the_verification(self):
        for key in ("if: false", "continue-on-error: true"):
            with self.subTest(key=key):
                self.fresh()
                self.edit("release.yml", "      - name: Verify the tag\n", f"      - name: Verify the tag\n        {key}\n")
                self.assertFails("gate step")

    def test_continue_on_error_on_the_gate_job(self):
        self.edit("release.yml", "    name: gate\n", "    name: gate\n    continue-on-error: true\n")
        self.assertFails("gate job has `continue-on-error`")

    def test_condition_on_the_ci_step(self):
        self.edit("release.yml", CI_STEP, "      - name: Run tools/ci.sh\n        if: false\n        run: tools/ci.sh\n")
        self.assertFails("gate step")

    # --- the checkout, the matrix, the runners
    def test_checkout_without_github_sha(self):
        for n, job in ((0, "gate"), (1, "build"), (2, "formula-build"), (3, "draft-release")):
            with self.subTest(job=job):
                self.fresh()
                self.edit_nth("release.yml", "          ref: ${{ github.sha }}\n", "", n)
                self.assertFails(f"checkout of job {job}")

    def test_gate_checkout_of_another_ref(self):
        self.edit("release.yml", "          ref: ${{ github.sha }}\n", "          ref: main\n")
        self.assertFails("checkout of job gate")

    def test_checkout_that_keeps_credentials(self):
        self.edit_nth("release.yml", "persist-credentials: false", "persist-credentials: true", 1)
        self.assertFails("persist-credentials: false")

    def test_runner_labels(self):
        self.assertPasses()
        text = (self.wf / "release.yml").read_text()
        for target, label in crw.RUNNERS.items():
            self.assertIn(f"target: {target}, runner: {label} }}", text)

    def test_retired_macos_label(self):
        self.edit("release.yml", "runner: macos-15 }", "runner: macos-14 }")
        self.assertFails("macos-14")

    def test_wrong_runner_for_a_target(self):
        self.edit("release.yml", "ubuntu-22.04-arm", "ubuntu-22.04")
        self.assertFails("aarch64-unknown-linux-gnu must build on ubuntu-22.04-arm")

    def test_fifth_or_windows_or_missing_target(self):
        win = "          - { target: x86_64-pc-windows-msvc, runner: windows-2022 }\n"
        last = "          - { target: x86_64-unknown-linux-gnu, runner: ubuntu-22.04 }\n"
        self.edit("release.yml", last, last + win)
        self.assertFails("exactly the targets")
        self.assertFails("Windows")
        self.fresh()
        self.edit("release.yml", last, "")
        self.assertFails("exactly the targets")

    def test_dist_config_targets_and_installers(self):
        path = self.tmp / "dist-workspace.toml"
        text = path.read_text()
        path.write_text(text.replace('"x86_64-unknown-linux-gnu"]', '"x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]'))
        self.assertFails("targets must be exactly")
        path.write_text(text.replace('"x86_64-unknown-linux-gnu"]', "]").replace(', ]', "]"))
        self.assertFails("targets must be exactly")
        path.write_text(text.replace('installers = ["homebrew"]', 'installers = ["shell", "homebrew"]'))
        self.assertFails("installers")

    def test_dist_config_short_action_sha(self):
        path = self.tmp / "dist-workspace.toml"
        path.write_text(path.read_text().replace(SHA, "d23441a"))
        self.assertFails("40-character")

    def test_dist_profile(self):
        path = self.tmp / "Cargo.toml"
        text = path.read_text()
        path.write_text(text.replace("[profile.dist]", "[profile.other]"))
        self.assertFails("[profile.dist] section is missing")
        path.write_text(text.replace('lto = "thin"', 'lto = "fat"'))
        self.assertFails('lto = "thin"')
        path.write_text(text.replace('inherits = "release"', 'inherits = "dev"'))
        self.assertFails('inherits = "release"')

    def test_dist_version_must_match(self):
        def main():
            out, err = io.StringIO(), io.StringIO()
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                code = crw.main(["--root", str(self.tmp), "--workflows", str(self.wf)])
            return code, err.getvalue()

        self.assertEqual(main()[0], 0)
        toml = self.tmp / "dist-workspace.toml"
        toml.write_text(toml.read_text().replace('cargo-dist-version = "0.34.0"', 'cargo-dist-version = "0.99.0"'))
        code, err = main()
        self.assertNotEqual(code, 0)
        self.assertIn('DIST_VERSION must be 0.99.0', err)
        self.edit("release.yml", 'DIST_VERSION: "0.34.0"', 'DIST_VERSION: "0.99.0"')
        self.assertEqual(main()[0], 0)

    def test_staged_folder_is_used(self):
        root = self.tmp
        self.assertEqual(crw.find_workflows(root, None), root / "release-staging")
        (root / ".github" / "workflows").mkdir(parents=True)
        shutil.copy(self.wf / "release.yml", root / ".github" / "workflows" / "release.yml")
        self.assertEqual(crw.find_workflows(root, None), root / ".github" / "workflows")

    # --- publishing, tags, notarisation
    def test_publishing_calls_in_every_spelling(self):
        steps = [
            "gh api repos/o/r/releases", "gh  release   edit v1 --draft=false", "gh -R o/r release edit v1",
            "gh --repo o/r release edit v1", "gh release delete v1", "gh release edit v1 --prerelease",
        ]
        for step in steps:
            for name in ("release.yml", "formula.yml"):
                with self.subTest(step=step, name=name):
                    self.fresh()
                    if name == "release.yml":
                        self.add_step(step)
                    else:
                        self.edit(name, "      - name: Push the formula", f"      - run: {step}\n      - name: Push the formula")
                    self.assertTrue(self.errors())

    def test_git_write_commands_in_every_spelling(self):
        steps = ["git push origin v1", "git  push", "git -C x push", "git -c a=b push", "/usr/bin/git push",
                 "git tag v1", "git -C x -c a=b tag -a v1", "echo x; git push", "dist host --steps=release"]
        for step in steps:
            with self.subTest(step=step):
                self.fresh()
                self.add_step(step)
                self.assertFails("git push" if "git" in step else "dist host")

    def test_second_git_push_in_formula(self):
        self.edit("formula.yml", "      - name: Push the formula", "      - run: git -C tap push\n      - name: Push the formula")
        self.assertFails("outside the formula push step")

    def test_normal_commands_pass(self):
        self.add_step("curl --proto '=https' -LsSf https://example.com/a//b -o x")
        self.add_step("gh release view v1 --json assets")
        self.add_step("git -C x commit -m 'tag it' && git fetch --no-tags origin")
        self.assertPasses()

    def test_draft_release_command_and_trigger_pass(self):
        text = (self.wf / "release.yml").read_text()
        self.assertIn("gh release create", text)
        self.assertIn("on:\n  push:", text)
        self.assertPasses()

    def test_publish_step_for_the_draft(self):
        self.add_step("gh release edit v1 --draft=false")
        self.assertFails("undrafts")

    def test_notarisation_step(self):
        self.add_step("xcrun notarytool submit x.zip")
        self.assertFails("notaris")

    # --- the formula job
    def test_formula_missing_secret_message(self):
        self.edit("formula.yml", "The owner creates it", "Create it")
        self.assertFails("missing-secret message")

    def test_formula_stops_for_a_tag_that_is_not_a_version(self):
        self.edit("formula.yml", "is not a version tag", "is odd")
        self.assertFails("not a version tag")

    def test_formula_checks_the_asset(self):
        self.edit("formula.yml", "grep -qx 'hydra.rb'", "grep -qx 'other.rb'")
        self.assertFails("hydra.rb asset")

    def test_failed_release_query_must_fail_the_job(self):
        forms = [
            "            if ! gh release view \"$TAG\" --json assets --jq '.assets[].name' | grep -qx 'hydra.rb'; then\n"
            "              assets=\n",
            "            assets=\"$(gh release view \"$TAG\" --json assets --jq '.assets[].name')\" || true\n",
            "            assets=\"$(gh release view \"$TAG\" --json assets --jq '.assets[].name')\"\n",
            "            if assets=\"$(gh release view \"$TAG\" --json assets --jq '.assets[].name')\"; then :; fi\n",
        ]
        for form in forms:
            with self.subTest(form=form):
                self.fresh()
                self.edit("formula.yml", ASSET_LINE, form)
                self.assertFails("failed query")

    def test_formula_step_must_stop_for_a_prerelease(self):
        self.edit("formula.yml", "[ \"${PRERELEASE:-}\" = \"true\" ] || ", "")
        self.assertFails("stop for a prerelease")
        self.fresh()
        self.edit("formula.yml", "      PRERELEASE: ${{ github.event.release.prerelease }}\n", "")
        self.assertFails("PRERELEASE")

    def test_tap_token_outside_the_push_step(self):
        self.edit("formula.yml", "      GH_REPO: ${{ github.repository }}\n",
                  "      GH_REPO: ${{ github.repository }}\n      HOMEBREW_TAP_TOKEN: ${{ secrets.HOMEBREW_TAP_TOKEN }}\n")
        self.assertFails("outside the push step")
        self.fresh()
        self.edit("formula.yml", "        id: check\n",
                  "        id: check\n        env:\n          T: ${{ secrets.HOMEBREW_TAP_TOKEN }}\n")
        self.assertFails("outside the push step")

    def test_push_step_without_its_condition(self):
        self.edit("formula.yml", "        if: steps.check.outputs.go == 'true'\n", "")
        self.assertFails("push step needs the condition")


@unittest.skipUnless(shutil.which("bash"), "bash is missing")
class FormulaCheckStepTest(unittest.TestCase):
    """Runs the command of the step `check` of the committed formula.yml with a fake gh."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="hydra-formula."))
        self.addCleanup(shutil.rmtree, self.tmp, True)
        text = (workflow_dir() / "formula.yml").read_text()
        lines = crw.code_lines(text)
        jobs = crw.split_jobs(crw.top_blocks(lines)["jobs"])
        steps = [s for job in jobs.values() for s in crw.parse_steps(job) if any("id: check" in l for l in s["raw"])]
        self.assertEqual(len(steps), 1)
        (self.tmp / "step.sh").write_text(steps[0]["run"] + "\n")
        bindir = self.tmp / "bin"
        bindir.mkdir()
        gh = bindir / "gh"
        gh.write_text('#!/bin/sh\n[ -z "$FAKE_GH_FAIL" ] || exit 1\nprintf \'%s\\n\' $FAKE_ASSETS\n')
        gh.chmod(0o755)
        self.bindir = bindir

    def run_step(self, tag, assets="hydra.rb", prerelease="false", fail=False):
        out, summary = self.tmp / "output", self.tmp / "summary"
        out.write_text("")
        summary.write_text("")
        env = {"PATH": f"{self.bindir}{os.pathsep}{os.environ['PATH']}", "TAG": tag, "PRERELEASE": prerelease,
               "GITHUB_OUTPUT": str(out), "GITHUB_STEP_SUMMARY": str(summary), "FAKE_ASSETS": assets,
               "FAKE_GH_FAIL": "1" if fail else ""}
        r = subprocess.run(["bash", "-e", str(self.tmp / "step.sh")], env=env, capture_output=True, text=True)
        return r, out.read_text().strip(), summary.read_text()

    def test_stable_release_with_the_asset(self):
        r, out, _ = self.run_step("v1.0.0")
        self.assertEqual((r.returncode, out), (0, "go=true"), r.stderr)

    def test_release_without_the_asset(self):
        r, out, summary = self.run_step("v1.0.0", assets="other.rb hydra.rb.sha256")
        self.assertEqual((r.returncode, out), (0, "go=false"), r.stderr)
        self.assertIn("no hydra.rb asset", summary)

    def test_tag_that_is_not_a_version(self):
        r, out, summary = self.run_step("nightly")
        self.assertEqual((r.returncode, out), (0, "go=false"), r.stderr)
        self.assertIn("not a version tag", summary)

    def test_failed_query_fails_the_step(self):
        r, out, _ = self.run_step("v1.0.0", fail=True)
        self.assertNotEqual(r.returncode, 0)
        self.assertEqual(out, "")

    def test_prerelease_never_pushes(self):
        r, out, summary = self.run_step("v1.0.0", prerelease="true")
        self.assertEqual((r.returncode, out), (0, "go=false"), r.stderr)
        self.assertIn("prerelease", summary)
        for tag in ("v1.0.0-rc.1", "v2.3.4-beta"):
            r, out, _ = self.run_step(tag)
            self.assertEqual((r.returncode, out), (0, "go=false"), tag)


class DistPlanTest(unittest.TestCase):
    @staticmethod
    def plan(archives=None, installers=("hydra.rb",), tag="v1.0.0", extra=()):
        archives = [f"hydra-{t}.tar.xz" for t in cdp.TARGETS] if archives is None else archives
        assets = [{"name": "hydra", "kind": "executable"}, {"name": cdp.RULE_FILE, "kind": "unknown"}]
        artifacts = {n: {"kind": "executable-zip", "assets": assets} for n in archives}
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
        code, err = self.run_main(json.dumps(self.plan(installers=("hydra.rb", "hydra-installer.sh"))))
        self.assertEqual(code, 1)
        self.assertIn("hydra-installer.sh", err)

    def test_archive_without_the_rule_file(self):
        plan = self.plan()
        name = f"hydra-{cdp.TARGETS[0]}.tar.xz"
        plan["artifacts"][name]["assets"] = [{"name": "hydra", "kind": "executable"}]
        code, err = self.run_main(json.dumps(plan))
        self.assertEqual(code, 1)
        self.assertIn(name, err)
        self.assertIn(cdp.RULE_FILE, err)
        del plan["artifacts"][name]["assets"]
        self.assertEqual(self.run_main(json.dumps(plan))[0], 1)

    def test_missing_formula(self):
        code, err = self.run_main(json.dumps(self.plan(installers=())))
        self.assertEqual(code, 1)
        self.assertIn("hydra.rb", err)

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



def run(cmd, cwd, check=True, env=None, input=None):
    return subprocess.run(cmd, cwd=cwd, check=check, capture_output=True, text=True, env=env, input=input)


@unittest.skipUnless(shutil.which("ssh-keygen") and shutil.which("git"), "ssh-keygen or git is missing")
class VerifyTagTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="hydra-tag."))
        self.addCleanup(shutil.rmtree, self.tmp, True)
        (self.tmp / "home").mkdir()
        (self.tmp / "scratch").mkdir()
        # No key, setting or file of the user is read: home, config and temporary files stay in the temp directory.
        self.env = {k: v for k, v in os.environ.items()
                    if not k.startswith(("GIT_", "GITHUB_", "SSH_")) and k != "DEFAULT_REF"}
        self.env.update(HOME=str(self.tmp / "home"), TMPDIR=str(self.tmp / "scratch"),
                        GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
        for name in ("owner", "other", "second"):
            run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", name, "-f", str(self.tmp / name)],
                self.tmp, env=self.env)
        self.repo = self.tmp / "repo"
        self.repo.mkdir()
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.name", "Test")
        self.git("config", "user.email", "test@example.invalid")
        self.git("config", "gpg.format", "ssh")
        self.git("config", "commit.gpgsign", "false")
        self.git("commit", "-q", "--allow-empty", "-m", "base")
        self.keys = self.repo / ".github"
        self.keys.mkdir()
        pub = (self.tmp / "owner.pub").read_text().split()
        (self.keys / "allowed_signers").write_text(f'owner namespaces="git" {pub[0]} {pub[1]}\n')
        self.git("add", ".github")
        self.git("commit", "-q", "-m", "keys")

    def git(self, *args, input=None):
        return run(["git", *args], self.repo, env=self.env, input=input)

    def commit_of(self, ref):
        return self.git("rev-parse", f"{ref}^{{commit}}").stdout.strip()

    def sign_with(self, key):
        self.git("config", "user.signingkey", str(self.tmp / f"{key}.pub"))

    def signed_tag(self, name="v1.0.0", key="owner", on="HEAD"):
        self.sign_with(key)
        self.git("tag", "-f", "-s", "-m", "t", name, on)

    def verify(self, tag="v1.0.0", sha="HEAD", default_ref=DEFAULT_REF, **env):
        if default_ref == DEFAULT_REF:
            self.git("update-ref", DEFAULT_REF, "refs/heads/main")
        e = dict(self.env)
        if sha is not None:
            e["GITHUB_SHA"] = self.commit_of(sha) if not (len(sha) == 40 and sha.isalnum()) else sha
        if default_ref is not None:
            e["DEFAULT_REF"] = default_ref
        e.update(env)
        return run([str(VERIFY), tag], self.repo, check=False, env=e)

    def assertRejected(self, r, *needles):
        self.assertNotEqual(r.returncode, 0, r.stdout)
        for needle in needles:
            self.assertIn(needle, r.stderr)

    def test_signed_merged_tag_passes(self):
        self.signed_tag()
        r = self.verify()
        self.assertEqual(r.returncode, 0, r.stderr)

    def test_moved_tag(self):
        self.signed_tag()
        pushed = self.commit_of("HEAD")
        self.git("commit", "-q", "--allow-empty", "-m", "later")
        self.signed_tag()
        moved = self.commit_of("HEAD")
        r = self.verify(sha=pushed)
        self.assertRejected(r, pushed, moved)
        self.assertEqual(self.verify(sha=moved).returncode, 0)

    def test_commit_not_on_the_default_branch(self):
        self.git("checkout", "-q", "-b", "side")
        self.git("commit", "-q", "--allow-empty", "-m", "side")
        self.signed_tag()
        side = self.commit_of("HEAD")
        self.git("checkout", "-q", "main")
        r = self.verify(sha=side)
        self.assertRejected(r, "not on the default branch")

    def test_openpgp_signature(self):
        commit = self.commit_of("HEAD")
        body = (f"object {commit}\ntype commit\ntag v1.0.0\ntagger Test <test@example.invalid> 1700000000 +0000\n\n"
                "msg\n-----BEGIN PGP SIGNATURE-----\n\nAAAA\n-----END PGP SIGNATURE-----\n")
        obj = self.git("hash-object", "-t", "tag", "-w", "--stdin", input=body).stdout.strip()
        self.git("update-ref", "refs/tags/v1.0.0", obj)
        r = self.verify()
        self.assertRejected(r, "Only SSH signatures are accepted")

    def test_mixed_signature_blocks(self):
        # git takes the last signature block of the tag. A valid SSH block must not hide an OpenPGP block.
        gpg = self.tmp / "fake-gpg"
        gpg.write_text("#!/bin/sh\necho\necho '[GNUPG:] GOODSIG 0123456789ABCDEF T'\nexit 0\n")
        gpg.chmod(0o755)
        self.git("config", "gpg.program", str(gpg))
        commit = self.commit_of("HEAD")
        body = (f"object {commit}\ntype commit\ntag v1.0.0\ntagger Test <test@example.invalid> 1700000000 +0000\n\n"
                "msg\n-----BEGIN SSH SIGNATURE-----\n\nAAAA\n-----END SSH SIGNATURE-----\n"
                "-----BEGIN PGP MESSAGE-----\n\nAAAA\n-----END PGP MESSAGE-----\n")
        obj = self.git("hash-object", "-t", "tag", "-w", "--stdin", input=body).stdout.strip()
        self.git("update-ref", "refs/tags/v1.0.0", obj)
        self.assertRejected(self.verify(), "not an SSH signature")

    def test_tag_signed_with_either_of_two_keys(self):
        lines = ""
        for name in ("owner", "second"):
            pub = (self.tmp / f"{name}.pub").read_text().split()
            lines += f'{name} namespaces="git" {pub[0]} {pub[1]}\n'
        (self.keys / "allowed_signers").write_text(lines)
        self.git("commit", "-q", "-a", "-m", "two keys")
        for key in ("owner", "second"):
            with self.subTest(key=key):
                self.signed_tag(key=key)
                r = self.verify()
                self.assertEqual(r.returncode, 0, r.stderr)
        self.signed_tag(key="other")
        self.assertRejected(self.verify(), "not signed with the key")

    def test_default_ref_must_be_a_full_ref(self):
        self.signed_tag()
        for ref in ("origin/main", "main"):
            with self.subTest(ref=ref):
                self.assertRejected(self.verify(default_ref=ref), "DEFAULT_REF")

    def test_tag_named_like_the_default_branch_does_not_replace_it(self):
        self.git("checkout", "-q", "-b", "side")
        pub = (self.tmp / "other.pub").read_text().split()
        (self.keys / "allowed_signers").write_text(f'evil namespaces="git" {pub[0]} {pub[1]}\n')
        self.git("commit", "-q", "-a", "-m", "foreign key")
        side = self.commit_of("HEAD")
        self.git("tag", "origin/main", side)
        self.signed_tag(key="other")
        self.git("checkout", "-q", "main")
        # The short name reads the tag `origin/main`: the foreign key and the unmerged commit would pass the key check.
        r = self.verify(sha=side)
        self.assertRejected(r, "not on the default branch")
        self.assertEqual(self.git("rev-parse", "origin/main").stdout.strip(), side)

    def test_tag_signed_with_other_key(self):
        self.signed_tag(key="other")
        r = self.verify()
        self.assertRejected(r, "not signed with the key")

    def test_missing_or_empty_key_file(self):
        self.signed_tag()
        (self.keys / "allowed_signers").write_text("\n")
        self.git("commit", "-q", "-a", "-m", "empty")
        r = self.verify()
        self.assertRejected(r, ".github/allowed_signers", "owner adds it", "missing or empty")
        self.git("rm", "-q", ".github/allowed_signers")
        self.git("commit", "-q", "-m", "gone")
        r = self.verify()
        self.assertRejected(r, "missing or empty")

    def test_key_file_is_read_from_the_default_branch_only(self):
        self.signed_tag()
        self.git("checkout", "-q", "-b", "side")
        (self.keys / "allowed_signers").write_text("\n")
        self.git("commit", "-q", "-a", "-m", "side change")
        self.assertEqual(self.verify(sha=self.commit_of("main")).returncode, 0)

    def test_unsigned_tag(self):
        self.git("tag", "-a", "-m", "t", "v1.0.0")
        r = self.verify()
        self.assertRejected(r, "is not signed.")

    def test_lightweight_tag(self):
        self.git("tag", "v1.0.0")
        r = self.verify()
        self.assertRejected(r, "lightweight")

    def test_other_name_inside_the_tag_object(self):
        self.signed_tag(name="v1.0.0")
        self.git("update-ref", "refs/tags/v2.0.0", "refs/tags/v1.0.0")
        self.git("tag", "-d", "v1.0.0")
        r = self.verify(tag="v2.0.0")
        self.assertRejected(r, "v1.0.0", "v2.0.0")

    def test_environment_must_be_set(self):
        self.signed_tag()
        for kwargs, needle in (({"sha": None}, "GITHUB_SHA"), ({"GITHUB_SHA": ""}, "GITHUB_SHA"),
                               ({"default_ref": None}, "DEFAULT_REF"), ({"DEFAULT_REF": ""}, "DEFAULT_REF")):
            with self.subTest(kwargs=kwargs):
                self.assertRejected(self.verify(**kwargs), needle)

    def test_leaves_no_file_in_the_scratch_directory(self):
        self.signed_tag()
        self.verify()
        self.verify(tag="v9.9.9")
        self.assertEqual(list((self.tmp / "scratch").iterdir()), [])


class DocsTest(unittest.TestCase):
    def test_key_text_and_the_prerelease_rule(self):
        doc = (ROOT / "docs" / "RELEASING.md").read_text()
        self.assertIn('Write one word as the principal, then `namespaces="git"`, then the first two fields of the '
                      '`.pub` file, unchanged. A hardware key works; the first field of its `.pub` file starts with '
                      '`sk-`. Add only the key that signs releases: the gate accepts every key in this file.', doc)
        self.assertIn("Only a stable release\n   updates the formula", doc)
        self.assertNotIn("every published release", doc)


if __name__ == "__main__":
    unittest.main()
