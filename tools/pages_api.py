#!/usr/bin/env python3
"""The GitHub REST calls of the Pages scripts (capability product-web, H14.33, H14.34).

  pages_api.py fetch --open-prs FILE --releases FILE   writes the open pull requests and the releases as JSON

The token comes from the environment (GITHUB_TOKEN) and is never printed. The tests use a fake of the class `Api`:
no test contacts the network.
"""
import argparse
import json
import os
import re
import sys
import urllib.request

REPO_RE = re.compile(r"(?!\.+/)[A-Za-z0-9_.-]+/(?!\.+$)[A-Za-z0-9_.-]+")
PAGES = 10


class Api:
    """Calls of the REST API of one repository."""

    def __init__(self, repo, token, base="https://api.github.com"):
        if not REPO_RE.fullmatch(repo or ""):
            raise ValueError("the repository name is not valid")
        self.repo = repo
        self.token = token
        self.base = base.rstrip("/")

    def request(self, method, path, body=None):
        data = None if body is None else json.dumps(body).encode("utf-8")
        req = urllib.request.Request(f"{self.base}/repos/{self.repo}{path}", data=data, method=method)
        req.add_header("Authorization", f"Bearer {self.token}")
        req.add_header("Accept", "application/vnd.github+json")
        req.add_header("X-GitHub-Api-Version", "2022-11-28")
        if data is not None:
            req.add_header("Content-Type", "application/json")
        with urllib.request.urlopen(req, timeout=30) as response:
            text = response.read().decode("utf-8")
        return json.loads(text) if text else None

    def pages(self, path):
        out = []
        sep = "&" if "?" in path else "?"
        for page in range(1, PAGES + 1):
            rows = self.request("GET", f"{path}{sep}per_page=100&page={page}")
            out += rows
            if len(rows) < 100:
                break
        return out

    def open_prs(self):
        return [{"number": p["number"]} for p in self.pages("/pulls?state=open")]

    def releases(self):
        return [
            {"tag_name": r["tag_name"], "draft": bool(r.get("draft")), "published_at": r.get("published_at")}
            for r in self.pages("/releases")
        ]

    def comments(self, number):
        return self.pages(f"/issues/{number}/comments")

    def create_comment(self, number, body):
        return self.request("POST", f"/issues/{number}/comments", {"body": body})

    def update_comment(self, comment_id, body):
        return self.request("PATCH", f"/issues/comments/{int(comment_id)}", {"body": body})


def from_env():
    return Api(
        os.environ.get("GITHUB_REPOSITORY", ""),
        os.environ.get("GITHUB_TOKEN", ""),
        os.environ.get("GITHUB_API_URL", "https://api.github.com"),
    )


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("fetch")
    p.add_argument("--open-prs", required=True)
    p.add_argument("--releases", required=True)
    args = ap.parse_args(argv[1:])
    api = from_env()
    with open(args.open_prs, "w", encoding="utf-8") as handle:
        json.dump(api.open_prs(), handle)
    with open(args.releases, "w", encoding="utf-8") as handle:
        json.dump(api.releases(), handle)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
