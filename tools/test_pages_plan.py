#!/usr/bin/env python3
"""Tests for tools/pages_plan.py, tools/pages_index.py and tools/pages_missing.py (no network, no git)."""
import contextlib
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import check_web_build as cwb  # noqa: E402
import pages_index  # noqa: E402
import pages_missing  # noqa: E402
import pages_plan as pp  # noqa: E402


def rel(tag, when, draft=False):
    return {"tag_name": tag, "draft": draft, "published_at": when}


RELEASES = [
    rel("v0.4.0", "2027-01-04T00:00:00Z"),
    rel("v0.3.0", "2027-01-03T00:00:00Z"),
    rel("v0.2.0", "2027-01-02T00:00:00Z"),
    rel("v0.1.0", "2027-01-01T00:00:00Z"),
]


def ops(**kw):
    return [(o["op"], o["entry"]) for o in pp.plan(**kw)]


class PlanTest(unittest.TestCase):
    def test_open_reopen_and_a_new_commit_put_the_preview(self):
        for action in ("opened", "reopened", "synchronize"):
            self.assertEqual(ops(event="pull_request", action=action, pr="12"), [("put", "pr/12")])

    def test_close_and_merge_remove_the_preview(self):
        self.assertEqual(ops(event="pull_request", action="closed", pr="12"), [("remove", "pr/12")])
        self.assertEqual(ops(event="pull_request", action="closed", pr="12", merged=True), [("remove", "pr/12")])

    def test_a_push_to_main_puts_main(self):
        self.assertEqual(ops(event="push"), [("put", "main")])

    def test_a_number_that_is_not_a_positive_decimal_integer_is_refused(self):
        for bad in ("12a", "-1", "", "../1", "1/2", "0", "01", " 1", "1\n", "\uff11"):
            with self.subTest(bad=bad), self.assertRaises(pp.Refused):
                pp.plan("pull_request", "opened", bad)

    def test_the_command_refuses_a_bad_number_and_writes_no_operation(self):
        for bad in ("12a", "-1", "", "../1", "1/2"):
            with self.subTest(bad=bad), tempfile.TemporaryDirectory() as tmp:
                out = Path(tmp) / "ops.json"
                env = {"PAGES_EVENT": "pull_request", "PAGES_ACTION": "opened", "PAGES_PR": bad}
                with mock_env(env), contextlib.redirect_stderr(io.StringIO()):
                    self.assertEqual(pp.main(["x", "--out", str(out)]), 2)
                self.assertFalse(out.exists())

    def test_the_command_writes_the_operations(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "ops.json"
            with mock_env({"PAGES_EVENT": "push"}), contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(pp.main(["x", "--out", str(out)]), 0)
            self.assertEqual(json.loads(out.read_text()), [{"op": "put", "entry": "main"}])

    def test_a_published_release_puts_its_page(self):
        self.assertEqual(ops(event="release", action="published", tag="v0.4.0", releases=RELEASES[:2]), [("put", "release/v0.4.0")])

    def test_a_deleted_release_removes_its_page(self):
        got = ops(event="release", action="deleted", tag="v0.4.0", releases=RELEASES[1:], existing=["release/v0.4.0"])
        self.assertEqual(got, [("remove", "release/v0.4.0")])

    def test_a_tag_outside_the_pattern_or_with_a_slash_is_refused(self):
        for tag in ("0.1.0", "v1.2", "v1.2.3/x", "release/v1.2.3", "v1.2.3 x", "v1.2.3\n", "../v1.2.3", "main"):
            with self.subTest(tag=tag), self.assertRaises(pp.Refused):
                pp.plan("release", "published", tag=tag, releases=RELEASES)

    def test_a_suffix_of_the_pattern_is_accepted(self):
        rel_ = [rel("v1.0.0-rc.1+b2", "2027-02-01T00:00:00Z")]
        self.assertEqual(ops(event="release", action="published", tag="v1.0.0-rc.1+b2", releases=rel_), [("put", "release/v1.0.0-rc.1+b2")])

    def test_an_edited_release_with_a_page_gives_no_operation(self):
        got = ops(event="release", action="edited", tag="v0.4.0", releases=RELEASES, existing=["release/v0.4.0", "release/v0.3.0", "release/v0.2.0"])
        self.assertEqual(got, [])

    def test_a_draft_gives_no_operation(self):
        drafts = [rel("v0.5.0", "2027-01-05T00:00:00Z", draft=True)] + RELEASES
        self.assertEqual(ops(event="release", action="edited", tag="v0.5.0", releases=drafts), [])
        self.assertEqual(ops(event="workflow_run", tag="v0.5.0", releases=drafts, run_event="push", run_conclusion="success"), [])

    def test_a_fourth_release_removes_the_oldest_page(self):
        existing = ["release/v0.3.0", "release/v0.2.0", "release/v0.1.0"]
        got = ops(event="release", action="published", tag="v0.4.0", releases=RELEASES, existing=existing)
        self.assertEqual(got, [("put", "release/v0.4.0"), ("remove", "release/v0.1.0")])

    def test_the_workflow_run_path_needs_a_successful_push_run_and_a_published_release(self):
        base = dict(event="workflow_run", tag="v0.4.0", releases=RELEASES)
        self.assertEqual(ops(**base, run_event="push", run_conclusion="success"), [("put", "release/v0.4.0")])
        self.assertEqual(ops(**base, run_event="push", run_conclusion="failure"), [])
        self.assertEqual(ops(**base, run_event="pull_request", run_conclusion="success"), [])
        self.assertEqual(ops(event="workflow_run", tag="v0.4.0", releases=[], run_event="push", run_conclusion="success"), [])

    def test_a_tag_without_a_page_to_build_gives_no_put(self):
        self.assertEqual(ops(event="push", built=False), [])
        self.assertEqual(ops(event="pull_request", action="closed", pr="3", built=False), [("remove", "pr/3")])

    def test_the_daily_run_removes_closed_previews_and_gone_releases_and_keeps_the_rest(self):
        existing = ["main", "pr/1", "pr/2", "release/v0.4.0", "release/v0.9.9", "release/v0.1.0"]
        got = ops(event="schedule", open_prs=[{"number": 2}], releases=RELEASES, existing=existing)
        self.assertEqual(got, [("remove", "pr/1"), ("remove", "release/v0.1.0"), ("remove", "release/v0.9.9")])
        self.assertEqual(ops(event="workflow_dispatch", open_prs=[2], releases=RELEASES, existing=["main", "pr/2"]), [])

    def test_an_operation_names_exactly_one_entry(self):
        for o in pp.plan("schedule", open_prs=[], releases=RELEASES, existing=["pr/1", "pr/2", "main", "release/v0.1.0"]):
            self.assertEqual(set(o), {"op", "entry"})
            self.assertRegex(o["entry"], pp.ENTRY_RE.pattern)


class mock_env:
    def __init__(self, values):
        self.values = values

    def __enter__(self):
        self.saved = dict(os.environ)
        for key in list(os.environ):
            if key.startswith("PAGES_"):
                del os.environ[key]
        os.environ.update(self.values)

    def __exit__(self, *exc):
        os.environ.clear()
        os.environ.update(self.saved)


class IndexTest(unittest.TestCase):
    def test_the_index_lists_exactly_the_entries(self):
        page = pages_index.render(["release/v1.0.0", "main", "pr/12", "pr/3"])
        import re
        links = re.findall(r'<a href="([^"]*)"', page)
        self.assertEqual(links, ["./main/", "./pr/3/", "./pr/12/", "./release/v1.0.0/"])
        self.assertEqual(re.findall(r"(?:src|action|srcset)=", page), [])

    def test_an_entry_name_is_escaped(self):
        page = pages_index.render(['pr/1"><script>x</script>'])
        self.assertNotIn("<script>", page)
        self.assertIn("&lt;script&gt;", page)

    def test_the_index_passes_the_checks_of_the_built_page(self):
        page = pages_index.render(["main", "pr/1", "release/v1.0.0"])
        self.assertEqual(cwb.csp_problems(page), [])
        self.assertEqual(cwb.html_url_problems("index.html", page), [])
        self.assertEqual(cwb.storage_problems("index.html", page), [])
        self.assertEqual(cwb.device_problems("index.html", page), [])

    def test_an_empty_index_has_no_link(self):
        self.assertNotIn("<a ", pages_index.render([]))


class MissingTest(unittest.TestCase):
    def test_it_lists_exactly_the_missing_published_releases_among_the_newest_three(self):
        drafts = [rel("v0.5.0", "2027-01-05T00:00:00Z", draft=True)] + RELEASES
        got = pages_missing.missing(drafts, ["main", "release/v0.3.0", "release/v0.1.0"])
        self.assertEqual(got, ["v0.4.0", "v0.2.0"])
        self.assertEqual(pages_missing.missing(RELEASES, ["release/v0.4.0", "release/v0.3.0", "release/v0.2.0"]), [])


if __name__ == "__main__":
    unittest.main()
