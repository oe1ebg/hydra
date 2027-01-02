#!/usr/bin/env python3
"""Tests for tools/pages_publish.py on temporary local repositories: a bare repository is the remote, no network."""
import contextlib
import io
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import pages_publish as pub  # noqa: E402

CSP = "default-src 'none'; connect-src 'self'"
INDEX = f'<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="{CSP}"></head><body></body></html>'


def sh(*args, cwd=None):
    env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@example.invalid", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@example.invalid")
    return subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True, check=True).stdout


def make_page(path, label="a", extra=None):
    path = Path(path)
    (path / "assets").mkdir(parents=True, exist_ok=True)
    (path / "index.html").write_text(INDEX + f"<!-- {label} -->", encoding="utf-8")
    (path / "assets" / "m.wasm").write_bytes(b"\0asm\1\0\0\0" + label.encode())
    for name, text in (extra or {}).items():
        (path / name).write_text(text, encoding="utf-8")
    return path


def make_tar(path, members):
    """members: list of (name, kind, data). kind: file, dir, symlink, hardlink, chr, fifo."""
    kinds = {"file": tarfile.REGTYPE, "dir": tarfile.DIRTYPE, "symlink": tarfile.SYMTYPE, "hardlink": tarfile.LNKTYPE,
             "chr": tarfile.CHRTYPE, "fifo": tarfile.FIFOTYPE}
    with tarfile.open(path, "w") as tar:
        for name, kind, data in members:
            info = tarfile.TarInfo(name)
            info.type = kinds[kind]
            if kind == "file":
                info.size = len(data)
                tar.addfile(info, io.BytesIO(data))
            else:
                if kind in ("symlink", "hardlink"):
                    info.linkname = data
                tar.addfile(info)
    return path


class GitCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="hydra-pages.")
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.remote = self.root / "remote.git"
        sh("git", "init", "--bare", "-q", str(self.remote))
        self.repo = self.root / "work"
        sh("git", "init", "-q", str(self.repo))
        sh("git", "remote", "add", "origin", str(self.remote), cwd=self.repo)
        sh("git", "config", "commit.gpgsign", "false", cwd=self.repo)
        sh("git", "config", "tag.gpgsign", "false", cwd=self.repo)
        self.page = make_page(self.root / "page", "a")

    def publish(self, ops, source="page", **kw):
        src = self.page if source == "page" else source
        return pub.publish(self.repo, "origin", ops, src, **kw)

    def files(self, ref="gh-pages"):
        out = sh("git", "ls-tree", "-r", "--name-only", ref, cwd=self.remote)
        return out.split()

    def remote_commits(self):
        return int(sh("git", "rev-list", "--count", "gh-pages", cwd=self.remote).strip())


class PublishTest(GitCase):
    def test_the_first_publish_creates_gh_pages_with_the_index_and_nojekyll(self):
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), [])
        self.publish([{"op": "put", "entry": "main"}])
        files = self.files()
        self.assertIn(".nojekyll", files)
        self.assertIn("index.html", files)
        self.assertIn("main/index.html", files)
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), ["main"])
        self.assertEqual(sh("git", "rev-list", "--max-parents=0", "gh-pages", cwd=self.remote).split(), sh("git", "rev-parse", "gh-pages", cwd=self.remote).split())

    def test_put_replace_and_remove_keep_the_other_entries(self):
        self.publish([{"op": "put", "entry": "main"}])
        self.publish([{"op": "put", "entry": "release/v1.0.0"}])
        self.publish([{"op": "put", "entry": "pr/7"}])
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), ["main", "pr/7", "release/v1.0.0"])
        new = make_page(self.root / "page2", "b")
        self.publish([{"op": "put", "entry": "pr/7"}], source=new)
        self.assertIn(b"b", sh("git", "show", "gh-pages:pr/7/index.html", cwd=self.remote).encode())
        self.assertIn("<!-- b -->", sh("git", "show", "gh-pages:pr/7/index.html", cwd=self.remote))
        self.assertIn("<!-- a -->", sh("git", "show", "gh-pages:main/index.html", cwd=self.remote))
        self.publish([{"op": "remove", "entry": "pr/7"}], source=None)
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), ["main", "release/v1.0.0"])
        index = sh("git", "show", "gh-pages:index.html", cwd=self.remote)
        self.assertEqual(re.findall(r'<a href="([^"]*)"', index), ["./main/", "./release/v1.0.0/"])
        self.assertIn(".nojekyll", self.files())

    def test_every_publish_is_one_orphan_commit(self):
        self.publish([{"op": "put", "entry": "main"}])
        self.publish([{"op": "put", "entry": "pr/1"}])
        self.assertEqual(self.remote_commits(), 1)

    def test_a_lost_race_is_applied_again_on_the_new_state(self):
        self.publish([{"op": "put", "entry": "main"}])
        other = self.root / "other"
        sh("git", "init", "-q", str(other))
        sh("git", "remote", "add", "origin", str(self.remote), cwd=other)
        other_page = make_page(self.root / "page3", "c")
        calls = []

        def race(attempt):
            calls.append(attempt)
            if attempt == 0:
                pub.publish(other, "origin", [{"op": "put", "entry": "release/v2.0.0"}], other_page)

        self.publish([{"op": "put", "entry": "pr/5"}], _before_push=race)
        self.assertEqual(calls, [0, 1])
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), ["main", "pr/5", "release/v2.0.0"])

    def test_a_push_that_always_loses_gives_up(self):
        other = self.root / "other"
        sh("git", "init", "-q", str(other))
        sh("git", "remote", "add", "origin", str(self.remote), cwd=other)
        count = []

        def race(attempt):
            count.append(attempt)
            pub.publish(other, "origin", [{"op": "put", "entry": f"pr/{attempt + 1}"}], make_page(self.root / f"p{attempt}", "d"))

        with self.assertRaises(pub.Stop) as raised:
            self.publish([{"op": "put", "entry": "main"}], tries=2, _before_push=race)
        self.assertEqual(raised.exception.code, pub.EXIT_RACE)
        self.assertNotIn("main", pub.entries_on_remote(self.repo, "origin"))

    def test_an_existing_release_page_is_never_replaced(self):
        self.publish([{"op": "put", "entry": "release/v1.0.0"}])
        before = sh("git", "rev-parse", "gh-pages", cwd=self.remote)
        new = make_page(self.root / "page2", "z")
        with self.assertRaises(pub.Stop) as raised:
            self.publish([{"op": "put", "entry": "release/v1.0.0"}], source=new)
        self.assertEqual(raised.exception.code, pub.EXIT_EXISTS)
        self.assertEqual(sh("git", "rev-parse", "gh-pages", cwd=self.remote), before)

    def test_a_release_page_that_appears_in_a_lost_race_is_refused_on_the_retry(self):
        self.publish([{"op": "put", "entry": "main"}])
        other = self.root / "other"
        sh("git", "init", "-q", str(other))
        sh("git", "remote", "add", "origin", str(self.remote), cwd=other)

        def race(attempt):
            if attempt == 0:
                pub.publish(other, "origin", [{"op": "put", "entry": "release/v1.0.0"}], make_page(self.root / "page9", "q"))

        with self.assertRaises(pub.Stop) as raised:
            self.publish([{"op": "put", "entry": "release/v1.0.0"}], _before_push=race)
        self.assertEqual(raised.exception.code, pub.EXIT_EXISTS)
        self.assertIn("<!-- q -->", sh("git", "show", "gh-pages:release/v1.0.0/index.html", cwd=self.remote))

    def test_a_full_site_pushes_nothing_and_writes_a_message_of_names_and_sizes(self):
        self.publish([{"op": "put", "entry": "main"}])
        before = sh("git", "rev-parse", "gh-pages", cwd=self.remote)
        message = self.root / "message.txt"
        with self.assertRaises(pub.Stop) as raised:
            self.publish([{"op": "put", "entry": "pr/9"}], limit=0.00001, message_out=message)
        self.assertEqual(raised.exception.code, pub.EXIT_FULL)
        self.assertEqual(sh("git", "rev-parse", "gh-pages", cwd=self.remote), before)
        lines = message.read_text().splitlines()
        self.assertRegex(lines[0], r"^The site is full\. Limit: .* MiB\.$")
        for line in lines[1:]:
            self.assertRegex(line, r"^(?:[A-Za-z0-9/._+-]+|total): [0-9]+ bytes$")
        self.assertTrue(any(l.startswith("main: ") for l in lines))

    def test_a_removal_is_allowed_on_a_full_site(self):
        self.publish([{"op": "put", "entry": "main"}])
        self.publish([{"op": "remove", "entry": "main"}], source=None, limit=0.00001)
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), [])

    def test_the_size_limit_has_a_default_and_takes_only_a_positive_integer(self):
        self.assertEqual(pub.limit_mb(None), pub.DEFAULT_LIMIT_MB)
        self.assertEqual(pub.DEFAULT_LIMIT_MB, 900)
        for bad in ("", "0", "-5", "1e3", "1.5", "abc", "\uff11\uff12", " 12", "12\n", "9999999"):
            self.assertEqual(pub.limit_mb(bad), pub.DEFAULT_LIMIT_MB, bad)
        self.assertEqual(pub.limit_mb("12"), 12)

    def test_an_operation_that_is_not_valid_is_refused(self):
        for ops in ([{"op": "put", "entry": "../x"}], [{"op": "put", "entry": "pr/1/2"}], [{"op": "drop", "entry": "main"}], "x",
                    [{"op": "put", "entry": "main"}, {"op": "put", "entry": "pr/1"}]):
            with self.subTest(ops=ops), self.assertRaises(pub.Stop) as raised:
                self.publish(ops)
            self.assertEqual(raised.exception.code, pub.EXIT_REFUSED)

    def test_a_page_with_a_link_is_refused(self):
        os.symlink("/", self.page / "link")
        with self.assertRaises(pub.Stop) as raised:
            self.publish([{"op": "put", "entry": "main"}])
        self.assertEqual(raised.exception.code, pub.EXIT_REFUSED)
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), [])


class ControlFileTest(GitCase):
    def refused_put(self, **kw):
        with self.assertRaises(pub.Stop) as raised:
            self.publish([{"op": "put", "entry": "main"}], **kw)
        self.assertEqual(raised.exception.code, pub.EXIT_REFUSED)
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), [])
        self.assertEqual(sh("git", "ls-remote", "--heads", "origin", cwd=self.repo), "")

    def test_a_page_with_a_control_file_is_refused_and_nothing_is_pushed(self):
        for rel in ("sub/.gitattributes", ".gitmodules", "a/b/.GitIgnore", "sub/.GIT"):
            with self.subTest(rel=rel):
                path = self.page / rel
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("x", encoding="utf-8")
                self.refused_put()
                path.unlink()

    def test_a_page_with_a_git_file_or_folder_is_refused(self):
        (self.page / ".git").write_text("gitdir: " + str(self.root / "elsewhere") + "\n", encoding="utf-8")
        self.refused_put()
        (self.page / ".git").unlink()
        (self.page / "deep" / ".git").mkdir(parents=True)
        self.refused_put()

    def test_a_normal_page_and_look_alike_names_still_publish(self):
        for rel in (".github/x.txt", "config.git", "git/x.txt"):
            path = self.page / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("x", encoding="utf-8")
        self.publish([{"op": "put", "entry": "main"}])
        self.assertIn("main/.github/x.txt", self.files())
        self.assertIn("main/git/x.txt", self.files())

    def test_a_tree_with_a_gitlink_or_an_executable_entry_is_refused(self):
        self.publish([{"op": "put", "entry": "main"}])
        before = sh("git", "rev-parse", "gh-pages", cwd=self.remote)
        hooks = {
            "gitlink": lambda repo, tree, env: pub.git_in_tree(repo, tree, "update-index", "--add", "--cacheinfo", "160000," + "1" * 40 + ",main/sub", env=env),
            "executable": lambda repo, tree, env: pub.git_in_tree(repo, tree, "update-index", "--chmod=+x", "main/index.html", env=env),
        }
        for name, hook in hooks.items():
            with self.subTest(name=name), self.assertRaises(pub.Stop) as raised:
                self.publish([{"op": "put", "entry": "pr/3"}], _before_write_tree=hook)
            self.assertEqual(raised.exception.code, pub.EXIT_REFUSED)
            self.assertEqual(sh("git", "rev-parse", "gh-pages", cwd=self.remote), before)

    def test_a_first_and_a_later_publish_have_only_plain_file_entries(self):
        self.publish([{"op": "put", "entry": "main"}])
        self.publish([{"op": "put", "entry": "pr/4"}])
        listing = sh("git", "ls-tree", "-r", "gh-pages", cwd=self.remote)
        self.assertTrue(listing.strip())
        self.assertEqual({line.split(" ", 1)[0] for line in listing.splitlines()}, {"100644"})


class UnpackTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="hydra-unpack.")
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.dest = self.root / "out" / "page"

    def refused(self, members, **kw):
        archive = make_tar(self.root / "a.tar", members)
        with self.assertRaises(pub.Stop) as raised:
            pub.safe_unpack(archive, self.dest, **kw)
        self.assertEqual(raised.exception.code, pub.EXIT_REFUSED)
        self.assertFalse(self.dest.exists(), "nothing is written")
        self.assertEqual(sorted(p.name for p in self.root.iterdir()), ["a.tar"])

    def test_a_clean_archive_unpacks(self):
        archive = make_tar(self.root / "a.tar", [("./", "dir", None), ("./index.html", "file", b"x"), ("./assets/", "dir", None), ("./assets/m.wasm", "file", b"yy")])
        pub.safe_unpack(archive, self.dest)
        self.assertEqual((self.dest / "index.html").read_bytes(), b"x")
        self.assertEqual((self.dest / "assets" / "m.wasm").read_bytes(), b"yy")

    def test_a_symbolic_link_is_refused(self):
        self.refused([("ok.txt", "file", b"x"), ("link", "symlink", "/etc")])

    def test_a_hard_link_is_refused(self):
        self.refused([("ok.txt", "file", b"x"), ("hard", "hardlink", "ok.txt")])

    def test_a_device_and_a_fifo_are_refused(self):
        self.refused([("dev", "chr", None)])
        self.refused([("pipe", "fifo", None)])

    def test_an_absolute_path_is_refused(self):
        self.refused([("ok.txt", "file", b"x"), ("/outside.txt", "file", b"x")])

    def test_a_path_with_dot_dot_is_refused_and_leaves_no_file_outside(self):
        self.refused([("ok.txt", "file", b"x"), ("../outside.txt", "file", b"x")])
        self.refused([("a/../../outside.txt", "file", b"x")])

    def test_too_many_files_and_too_many_bytes_are_refused_before_anything_is_written(self):
        self.refused([("a", "file", b"x"), ("b", "file", b"x"), ("c", "file", b"x")], max_files=2)
        self.refused([("a", "file", b"12345"), ("b", "file", b"12345")], max_bytes=9)

    def test_a_git_control_file_is_refused_before_anything_is_written(self):
        for name in (".git", "sub/.git", ".gitattributes", "sub/.gitattributes", ".gitmodules", ".gitignore", ".GitAttributes",
                     "a/.GITIGNORE/x.txt", "./sub/.git"):
            with self.subTest(name=name):
                self.refused([("ok.txt", "file", b"x"), (name, "file", b"gitdir: PATH\n")])

    def test_look_alike_names_are_unpacked(self):
        archive = make_tar(self.root / "a.tar", [(".github", "file", b"x"), ("config.git", "file", b"y"), ("git/", "dir", None), ("git/z", "file", b"z")])
        pub.safe_unpack(archive, self.dest)
        self.assertEqual(sorted(p.name for p in self.dest.iterdir()), [".github", "config.git", "git"])

    def test_an_archive_that_is_not_an_archive_is_refused(self):
        (self.root / "a.tar").write_bytes(b"not a tar file" * 100)
        with self.assertRaises(pub.Stop):
            pub.safe_unpack(self.root / "a.tar", self.dest)


class CommandTest(GitCase):
    def run_main(self, *argv, env=None):
        saved = dict(os.environ)
        os.environ.update(env or {})
        try:
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()) as err:
                code = pub.main(["x", *argv])
        finally:
            os.environ.clear()
            os.environ.update(saved)
        return code, err.getvalue()

    def archive_of(self, page):
        path = self.root / "site.tar"
        with tarfile.open(path, "w") as tar:
            tar.add(page, arcname=".")
        return path

    def ops_file(self, ops):
        path = self.root / "ops.json"
        path.write_text(json.dumps(ops))
        return path

    def test_apply_unpacks_checks_and_publishes_a_clean_page(self):
        code, _ = self.run_main("apply", "--repo", str(self.repo), "--ops", str(self.ops_file([{"op": "put", "entry": "main"}])),
                                "--archive", str(self.archive_of(self.page)))
        self.assertEqual(code, 0)
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), ["main"])

    def test_a_device_api_call_in_the_artifact_publishes_nothing(self):
        make_page(self.page, "a", {"assets/app.js": "foo(navigator.usb.requestDevice())"})
        code, err = self.run_main("apply", "--repo", str(self.repo), "--ops", str(self.ops_file([{"op": "put", "entry": "main"}])),
                                  "--archive", str(self.archive_of(self.page)))
        self.assertEqual(code, pub.EXIT_CHECK)
        self.assertIn("device API", err)
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), [])

    def test_origin_storage_in_the_artifact_publishes_nothing(self):
        make_page(self.page, "a", {"assets/app.js": "document.cookie='a=b'"})
        code, _ = self.run_main("apply", "--repo", str(self.repo), "--ops", str(self.ops_file([{"op": "put", "entry": "main"}])),
                                "--archive", str(self.archive_of(self.page)))
        self.assertEqual(code, pub.EXIT_CHECK)
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), [])

    def test_a_link_in_the_archive_publishes_nothing(self):
        make_tar(self.root / "site.tar", [("index.html", "file", b"x"), ("l", "symlink", "/etc/passwd")])
        code, _ = self.run_main("apply", "--repo", str(self.repo), "--ops", str(self.ops_file([{"op": "put", "entry": "main"}])),
                                "--archive", str(self.root / "site.tar"))
        self.assertEqual(code, pub.EXIT_REFUSED)
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), [])

    def test_a_put_without_an_archive_is_refused_and_no_operation_is_a_no_op(self):
        code, _ = self.run_main("apply", "--repo", str(self.repo), "--ops", str(self.ops_file([{"op": "put", "entry": "main"}])))
        self.assertEqual(code, pub.EXIT_REFUSED)
        code, _ = self.run_main("apply", "--repo", str(self.repo), "--ops", str(self.ops_file([])))
        self.assertEqual(code, 0)
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), [])

    def test_the_size_variable_gives_the_exit_code_for_full(self):
        (self.page / "assets" / "big.bin").write_bytes(b"\0" * (2 * 1024 * 1024))
        message = self.root / "message.txt"
        code, _ = self.run_main("apply", "--repo", str(self.repo), "--ops", str(self.ops_file([{"op": "put", "entry": "main"}])),
                                "--archive", str(self.archive_of(self.page)), "--message-out", str(message),
                                env={"PAGES_SIZE_LIMIT_MB": "1"})
        self.assertEqual(code, 3)
        self.assertEqual(pub.entries_on_remote(self.repo, "origin"), [])
        self.assertIn("main: ", message.read_text())

    def test_entries_writes_the_list(self):
        self.publish([{"op": "put", "entry": "pr/4"}])
        out = self.root / "existing.json"
        code, _ = self.run_main("entries", "--repo", str(self.repo), "--out", str(out))
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(out.read_text()), ["pr/4"])


if __name__ == "__main__":
    unittest.main()
