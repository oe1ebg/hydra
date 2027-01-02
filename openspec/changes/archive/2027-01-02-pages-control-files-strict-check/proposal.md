## Why

The review of the Pages change (issue 65) found two gaps. The publish script unpacks an archive with a member such
as `sub/.git` or `.gitattributes`, and git can read such a file as control data. The workflow check lets a job
run a shell, a checkout by an environment value, a loose `if` or an extra env entry, and each of these can undo the
rules of the deploy job.

## What Changes

- The unpack step refuses a whole archive that has a path part equal to `.git`, `.gitattributes`, `.gitmodules` or
  `.gitignore`, with case ignored (H14.37).
- The put step refuses a page source with such a part, before `git add` and without a push. After `write-tree` it lists the tree
  recursively and refuses any entry whose mode is not `100644` (H14.37).
- The workflow check is strict (H14.38): runner `ubuntu-22.04` only, no `container:` or `services:`, only the job keys
  and step keys that the workflow uses, the exact `if` of deploy and comment, checkout inputs `ref` and
  `persist-credentials` only, `refs/heads/main` exactly for deploy and comment, env names `PAGES_*` or `GITHUB_TOKEN`,
  env values that read only `number` and `merged` of the pull request, and none of the words `sh`, `bash`, `node`,
  `tar`, `eval`, `source`, `git` as a word in a run block of deploy or comment.
- The workflow file does not change. It passes the strict check as it is.

Choices of the smallest kind, named here for the PR text:
- The name match is exact for each path part, with case ignored. Short names and names with a trailing dot are not matched.
- The mode check reads the recursive file list of the tree that was written.
- The expected `if` texts and run lines are the texts of the workflow of today.
- An env value of deploy or comment may not read a pull request field other than `number` and `merged`. A pull
  request title fails whatever the name of the env entry.
- Today's run blocks of deploy and comment have none of the refused words, so no line is allowed. A path counts by its
  last part, so `site.tar` is not the word `tar`.
- The tests push nothing, do not contact GitHub and do not need the network. Git tests switch signing off in their
  temporary repositories.

## PR notes

Settings step for the owner. In the repository settings, open Pages and set the source to "Deploy from a branch".
Choose the branch `gh-pages` and the folder root. The workflow does not do this step.

What is served before and after:
- Before the step, the site shows the last page that the older workflow deployed. The new workflow pushes to
  `gh-pages`, and nothing reads that branch yet.
- After the step, the site serves the index of `gh-pages`, with `main/`, `pr/N/` and `release/TAG/`.
- The Pages address is the usual one of the repository: the owner name as the host prefix and the repository name as the
  path. It is not written in any tracked file.

Environment note. No job uses an environment. The deploy job pushes with the job token and a lease, and there is no
deployment record of an environment.

Differences to the issue:
- No rebuild on `edited`. The event is listed, and it does not build a page.
- The daily run lists missing release pages and builds none.
- `workflow_run` publishes only for a published release.
- No preview for pull requests of Dependabot.
- The default size limit is 900 MiB.
- Limits of the archive: at most 20000 files and 512 MiB, and only regular files and folders.
- No environment.
- The comment job has `contents: read`.

What did not run on GitHub:
- A push with the job token.
- A pull request from a fork.
- The removal of a preview on close.
- The daily run.
- Release events.
- The Pages switch.

## Out of scope

- Any change of the workflow file, of the triggers, permissions, pins or the three jobs.
- Any change of the page, of a repository setting or of the Release workflow.
- A write path, a device access.

## Kit layers

None. The change uses no rigpack layer.
