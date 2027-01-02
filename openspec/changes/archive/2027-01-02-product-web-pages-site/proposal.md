## Why

The Pages workflow makes one page from the default branch with the official Pages actions. The owner wants more
entries on one site: the page of `main`, a preview for each pull request and a page for each published release. The
official actions cannot keep several entries, so the site moves to the branch `gh-pages`.

## What Changes

- The workflow publishes to the branch `gh-pages` through plain git. The site has an index and the entries `main/`,
  `pr/N/` and `release/TAG/`.
- Three kinds of job: a build job with read access, one deploy job that can write and runs only scripts of the default
  branch, and a comment job for a failed build.
- New scripts in `tools/`: `pages_plan.py` (operations of an event), `pages_publish.py` (unpack, check, publish with a
  lease), `pages_index.py` (the index), `pages_comment.py` and `pages_api.py` (one comment for each pull request),
  `pages_missing.py` (the finder). All are tested on temporary repositories and with a fake of the API.
- The workflow check (`tools/check_pages_workflow.py`) reads the file as data and checks permissions, triggers,
  conditions, checkouts, expressions and force flags. The check of the built page fails for origin storage.
- Changed: H14.20, H14.22, H14.23, H14.24. New: H14.26 to H14.36.
- The README and `docs/RELEASING.md` name the entries and the release page.

## Out of scope

- A rebuild of release pages by the daily run: it removes pages and reports missing ones, and builds none.
- Any change of the page itself, of the Release workflow or of a repository setting.
- A write path, a device access, a custom domain.

## Kit layers

None. The change uses no rigpack layer.
