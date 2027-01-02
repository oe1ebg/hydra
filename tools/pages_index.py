#!/usr/bin/env python3
"""Generates the root index.html of the Pages site (capability product-web, H14.31).

The index has a relative link to every entry and to nothing else. It loads nothing from another origin and carries a
Content-Security-Policy whose connect-src is 'self' only.

Usage: pages_index.py ENTRY... > index.html
"""
import html
import re
import sys

ENTRY_RE = re.compile(r"main|pr/[1-9][0-9]*|release/v[0-9]+\.[0-9]+\.[0-9]+[A-Za-z0-9.+-]*")
CSP = "default-src 'none'; connect-src 'self'; base-uri 'none'; form-action 'none'"


def order(entry):
    """main first, then the previews by number, then the releases."""
    if entry == "main":
        return (0, 0, entry)
    if entry.startswith("pr/"):
        return (1, int(entry[3:]), entry)
    return (2, 0, entry)


def render(entries):
    """The index page for the entries. An entry name is HTML-escaped in the link and in the text."""
    rows = []
    for entry in sorted(set(entries), key=lambda e: order(e) if ENTRY_RE.fullmatch(e) else (3, 0, e)):
        name = html.escape(entry, quote=True)
        rows.append(f'    <li><a href="./{name}/">{name}</a></li>')
    body = "\n".join(rows) if rows else "    <li>No page yet.</li>"
    return (
        "<!doctype html>\n"
        '<html lang="en">\n'
        "<head>\n"
        '  <meta charset="utf-8">\n'
        f'  <meta http-equiv="Content-Security-Policy" content="{CSP}">\n'
        "  <title>hydra pages</title>\n"
        "</head>\n"
        "<body>\n"
        "  <h1>hydra pages</h1>\n"
        "  <ul>\n"
        f"{body}\n"
        "  </ul>\n"
        "</body>\n"
        "</html>\n"
    )


def main(argv):
    sys.stdout.write(render(argv[1:]))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
