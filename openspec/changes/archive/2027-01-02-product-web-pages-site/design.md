## Context

The site must hold several entries at once. The official Pages actions replace the whole site, so the site moves to the
branch `gh-pages` and the workflow writes to it with git. The owner sets the Pages source to that branch after the first
publish.

## Decisions

- **Three jobs.** `build` has `contents: read` and runs the code of a pull request or a tag. `deploy` has
  `contents: write` and `pull-requests: write` and runs only scripts of the default branch. `comment` has
  `contents: read` and `pull-requests: write` and writes the comment for a failed build. The deploy job has no
  `github-pages` environment: a push to a branch needs none.
- **The artifact is data.** The build job packs the page into one tar archive. The deploy job unpacks it with
  `pages_publish.py`, which refuses a link, a device, a FIFO, an absolute path, a `..` path and an archive over a limit
  of files or bytes before it writes a file. Then `check_web_build.py built` of the default branch checks the tree.
- **One orphan commit, a lease.** Each publish builds the new tree from the fetched state and pushes one orphan commit
  with `--force-with-lease=gh-pages:<commit>`. A refused push fetches, applies the operation again and retries four
  times. The first publish works without the branch.
- **Release pages are never replaced.** The publish script refuses a put on an existing release entry, also in a retry.
  Only the newest three published, non-draft releases keep a page (by publish time).
- **Text of a pull request stays out of commands.** No run block holds an expression. Such text reaches a step only
  through `env:`, and the scripts read numbers and tags only after a strict pattern check.
- **Size limit.** The default is 900 MiB. The optional repository variable `PAGES_SIZE_LIMIT_MB` (a positive decimal
  integer) sets another limit. The exit code for a full site is 3.
- **Smallest option for the daily run.** It removes pages and reports the missing release pages. It builds none.
- **Dependabot and forks.** A fork pull request builds and publishes nothing. A pull request of Dependabot gets no
  deploy job and no comment job.

## Differences to the issue

- The deploy job has no `github-pages` environment.
- The comment job has `contents: read`, for the checkout of the default branch.
- The artifact is one tar archive, not the page folder.

## Consequences

- Until the default branch has the scripts, the deploy job publishes nothing and ends with a note. The first preview
  comes with the next pull request.
- The owner sets Settings, Pages, Deploy from a branch, `gh-pages`, folder `/` after the first publish. Before the switch,
  the last deployment stays served. After it, the page moves from `/` to `/main/`.
- The owner may have to admit `gh-pages` in the environment `github-pages`. This is not verified.
