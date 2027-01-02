#!/usr/bin/env python3
"""Writes the comment of a pull request about its preview (capability product-web, H14.34, H14.35).

  pages_comment.py --kind preview|removed|failed|full --pr N [--message-file FILE]

One comment for each pull request, found by a hidden marker and updated in place. The link is built at run time from
the repository owner and name. The body holds no text under the control of a pull request: only the number, the
owner and name of the repository, and lines of entry names and sizes from the publish script, which are checked.
"""
import argparse
import re
import sys

import pages_api
import pages_plan

MARKER = "<!-- hydra-pages-preview -->"
BOT = "github-actions[bot]"
HOST = ".".join(("github", "io"))
MESSAGE_LINE_RE = re.compile(
    r"The site is full\. Limit: [0-9]+ MiB\.|(?:[A-Za-z0-9/._+-]+|total): [0-9]+ bytes"
)


def preview_url(repo, number):
    owner, name = repo.split("/", 1)
    return f"https://{owner.lower()}.{HOST}/{name}/pr/{number}/"


def clean_message(text):
    """Only the lines that the publish script writes: entry names and sizes."""
    return "\n".join(line for line in (text or "").splitlines() if MESSAGE_LINE_RE.fullmatch(line))


def body_for(kind, repo, number, message=""):
    number = pages_plan.pr_number(number)
    if kind == "preview":
        text = f"The preview of this pull request is at {preview_url(repo, number)}"
    elif kind == "removed":
        text = "The preview of this pull request was removed."
    elif kind == "failed":
        text = "The build of the page failed: there is no preview for this commit."
    elif kind == "full":
        text = "The preview was not published.\n\n" + clean_message(message)
    else:
        raise ValueError("unknown kind")
    return f"{MARKER}\n{text.strip()}\n"


def write_comment(api, number, body):
    """Updates the comment with the marker, or adds it when there is none. Returns 'updated' or 'created'."""
    for comment in api.comments(number):
        user = comment.get("user") or {}
        if MARKER in (comment.get("body") or "") and user.get("login") == BOT:
            api.update_comment(comment["id"], body)
            return "updated"
    api.create_comment(number, body)
    return "created"


def main(argv, api=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--kind", required=True, choices=["preview", "removed", "failed", "full"])
    ap.add_argument("--pr", required=True)
    ap.add_argument("--message-file")
    args = ap.parse_args(argv[1:])
    api = api or pages_api.from_env()
    message = ""
    if args.message_file:
        try:
            with open(args.message_file, encoding="utf-8") as handle:
                message = handle.read()
        except OSError:
            message = ""
    try:
        body = body_for(args.kind, api.repo, args.pr, message)
    except pages_plan.Refused as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    print(write_comment(api, args.pr, body))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
