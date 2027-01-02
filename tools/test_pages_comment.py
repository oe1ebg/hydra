#!/usr/bin/env python3
"""Tests for tools/pages_comment.py and tools/pages_api.py with a fake of the API: no test contacts the network."""
import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import pages_api  # noqa: E402
import pages_comment as pc  # noqa: E402
import pages_plan  # noqa: E402
import pages_publish  # noqa: E402

TITLE = "$(id) `id`; <script>alert('x')</script> \"quoted\" & more"


class FakeApi:
    """Keeps the comments of pull requests in memory."""

    def __init__(self, repo="Owner-X/some.repo"):
        self.repo = repo
        self.store = {}
        self.next_id = 1
        self.calls = []

    def comments(self, number):
        self.calls.append(("list", number))
        return [dict(c) for c in self.store.get(str(number), [])]

    def create_comment(self, number, body):
        self.calls.append(("create", number))
        self.store.setdefault(str(number), []).append({"id": self.next_id, "body": body, "user": {"login": pc.BOT}})
        self.next_id += 1

    def update_comment(self, comment_id, body):
        self.calls.append(("update", comment_id))
        for comments in self.store.values():
            for c in comments:
                if c["id"] == comment_id:
                    c["body"] = body


class CommentTest(unittest.TestCase):
    def test_the_same_marker_is_used_for_every_kind(self):
        for kind in ("preview", "removed", "failed", "full"):
            self.assertTrue(pc.body_for(kind, "o/r", "7", "").startswith(pc.MARKER), kind)

    def test_the_second_write_updates_and_does_not_add(self):
        api = FakeApi()
        self.assertEqual(pc.write_comment(api, "7", pc.body_for("preview", api.repo, "7")), "created")
        self.assertEqual(pc.write_comment(api, "7", pc.body_for("removed", api.repo, "7")), "updated")
        self.assertEqual(pc.write_comment(api, "7", pc.body_for("failed", api.repo, "7")), "updated")
        self.assertEqual(len(api.store["7"]), 1)
        self.assertIn("build of the page failed", api.store["7"][0]["body"])

    def test_a_comment_of_another_user_with_the_marker_is_not_touched(self):
        api = FakeApi()
        api.store["7"] = [{"id": 99, "body": pc.MARKER + "\nfake", "user": {"login": "someone"}}]
        self.assertEqual(pc.write_comment(api, "7", pc.body_for("preview", api.repo, "7")), "created")
        self.assertEqual(api.store["7"][0]["body"], pc.MARKER + "\nfake")

    def test_the_link_is_built_from_the_owner_and_the_name(self):
        body = pc.body_for("preview", "Owner-X/some.repo", "12")
        self.assertIn("owner-x.", body)
        self.assertIn("/some.repo/pr/12/", body)

    def test_the_removed_and_failed_texts_say_so(self):
        self.assertIn("removed", pc.body_for("removed", "o/r", "7"))
        self.assertIn("failed", pc.body_for("failed", "o/r", "7"))

    def test_a_number_that_is_not_valid_is_refused(self):
        for bad in ("1a", "../1", "", "0"):
            with self.assertRaises(pages_plan.Refused):
                pc.body_for("preview", "o/r", bad)

    def test_the_full_comment_carries_only_names_and_sizes(self):
        message = "The site is full. Limit: 900 MiB.\nmain: 10 bytes\npr/3: 20 bytes\ntotal: 30 bytes\n" \
                  f"{TITLE}\nmain: $(id) bytes\n<script>: 1 bytes\n"
        body = pc.body_for("full", "o/r", "3", message)
        for line in ("The site is full. Limit: 900 MiB.", "main: 10 bytes", "pr/3: 20 bytes", "total: 30 bytes"):
            self.assertIn(line, body)
        self.assertNotIn("script", body)
        self.assertNotIn("$(id)", body)

    def test_a_title_with_shell_and_html_characters_reaches_no_command_and_no_body(self):
        api = FakeApi()
        recorded = []
        real_popen = subprocess.Popen

        class Spy(real_popen):
            def __init__(self, args, *a, **kw):
                recorded.append(args if isinstance(args, str) else " ".join(map(str, args)))
                super().__init__(args, *a, **kw)

        env = {"PAGES_TITLE": TITLE, "PAGES_BRANCH": TITLE, "PR_TITLE": TITLE, "PAGES_PR": "7"}
        saved = dict(os.environ)
        os.environ.update(env)
        subprocess.Popen = Spy
        try:
            with tempfile.TemporaryDirectory() as tmp:
                out = Path(tmp) / "ops.json"
                with contextlib.redirect_stdout(io.StringIO()):
                    os.environ.update({"PAGES_EVENT": "pull_request", "PAGES_ACTION": "opened"})
                    self.assertEqual(pages_plan.main(["x", "--out", str(out)]), 0)
                    for kind in ("preview", "removed", "failed"):
                        self.assertEqual(pc.main(["x", "--kind", kind, "--pr", "7"], api=api), 0)
                    repo = Path(tmp) / "repo"
                    remote = Path(tmp) / "remote.git"
                    subprocess.run(["git", "init", "-q", str(repo)], check=True, capture_output=True)
                    subprocess.run(["git", "init", "--bare", "-q", str(remote)], check=True, capture_output=True)
                    self.assertEqual(pages_publish.entries_on_remote(repo, str(remote)), [])
        finally:
            subprocess.Popen = real_popen
            os.environ.clear()
            os.environ.update(saved)
        self.assertTrue(recorded)
        for command in recorded:
            self.assertNotIn("alert", command)
            self.assertNotIn("$(id)", command)
        for body in (c["body"] for c in api.store["7"]):
            for part in ("$(id)", "`id`", "<script>", "alert", "quoted"):
                self.assertNotIn(part, body)

    def test_the_command_reads_a_message_file_and_writes_one_comment(self):
        api = FakeApi()
        with tempfile.TemporaryDirectory() as tmp:
            message = Path(tmp) / "m.txt"
            message.write_text("The site is full. Limit: 1 MiB.\nmain: 5 bytes\n")
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(pc.main(["x", "--kind", "full", "--pr", "4", "--message-file", str(message)], api=api), 0)
                self.assertEqual(pc.main(["x", "--kind", "full", "--pr", "4", "--message-file", str(message)], api=api), 0)
        self.assertEqual(len(api.store["4"]), 1)
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(pc.main(["x", "--kind", "preview", "--pr", "4/5"], api=api), 2)

    def test_no_file_holds_the_pages_address_with_a_subdomain(self):
        for name in ("pages_comment.py", "pages_api.py", "test_pages_comment.py"):
            text = (ROOT / "tools" / name).read_text(encoding="utf-8")
            host = "github" + "." + "io"
            self.assertNotRegex(text, r"[A-Za-z0-9-]\." + host.replace(".", r"\."))


class ApiTest(unittest.TestCase):
    def test_a_repository_name_that_is_not_valid_is_refused(self):
        for bad in ("", "a", "a/b/c", "a b/c", "../x"):
            with self.assertRaises(ValueError):
                pages_api.Api(bad, "t")

    def test_the_lists_are_reduced_to_the_fields_of_the_plan(self):
        api = pages_api.Api("o/r", "t")
        rows = {
            "/pulls?state=open": [{"number": 3, "title": TITLE}],
            "/releases": [{"tag_name": "v1.0.0", "draft": False, "published_at": "2027-01-01T00:00:00Z", "name": TITLE, "body": TITLE}],
        }
        api.pages = lambda path: rows[path]
        self.assertEqual(api.open_prs(), [{"number": 3}])
        self.assertEqual(api.releases(), [{"tag_name": "v1.0.0", "draft": False, "published_at": "2027-01-01T00:00:00Z"}])
        self.assertNotIn("alert", json.dumps(api.releases()))


if __name__ == "__main__":
    unittest.main()
