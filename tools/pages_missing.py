#!/usr/bin/env python3
"""Lists the releases among the newest three that the site has no page for (capability product-web, H14.33).

  pages_missing.py --existing FILE --releases FILE

The daily run reports them and builds nothing. One line for each missing page. The output is empty when none is missing.
"""
import argparse
import json
import sys

import pages_plan


def missing(releases, existing):
    existing = set(existing or [])
    return [tag for tag in pages_plan.newest(releases) if f"release/{tag}" not in existing]


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--existing", required=True)
    ap.add_argument("--releases", required=True)
    args = ap.parse_args(argv[1:])
    tags = missing(pages_plan.read_json(args.releases), pages_plan.read_json(args.existing))
    for tag in tags:
        print(f"The release {tag} has no page.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
