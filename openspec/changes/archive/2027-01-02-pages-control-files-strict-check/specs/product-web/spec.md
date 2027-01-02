## ADDED Requirements

### Requirement: H14.37 No git control files and only plain files in the published tree
The publish script SHALL refuse, with exit code 2 and without a push, an archive or a page with a path part equal to `.git`, `.gitattributes`, `.gitmodules` or `.gitignore` (case ignored), and a written tree with an entry whose mode is not `100644`. An archive SHALL be refused before any file is written. Names such as `.github`, `config.git` and `git` SHALL stay allowed.

Tests: `ControlFileTest`, `UnpackTest`

#### Scenario: Control file in the archive
- **WHEN** an archive has the member `sub/.git`
- **THEN** the unpack exits with code 2 and the target folder holds no file

#### Scenario: Control file in the page
- **WHEN** a put has a page source with `sub/.gitattributes`
- **THEN** the exit code is 2, `git add` does not run and `gh-pages` on the remote is unchanged

#### Scenario: Other mode
- **WHEN** the tree that `write-tree` wrote, listed recursively, has a gitlink entry or an executable entry
- **THEN** the exit code is 2 and nothing is pushed

### Requirement: H14.38 Strict workflow check
`tools/check_pages_workflow.py` SHALL fail on each job or step that leaves the shape of the workflow of the repository, which SHALL pass. It SHALL check the runner, the job keys and step keys, the `if` of deploy and comment, the checkout inputs and ref, the env of deploy and comment, and the run words of deploy and comment.

Tests: `PagesWorkflowTest`, the tests under the comment `H14.38`

#### Scenario: Runner and keys
- **WHEN** a job has `container:`, `services:` or a `runs-on` other than `ubuntu-22.04`, or a job key or step key outside the keys of the workflow (job: `name`, `needs`, `if`, `runs-on`, `permissions`, `outputs`, `steps`; step: `uses`, `with`, `id`, `name`, `run`, `if`, `env`)
- **THEN** the check fails

#### Scenario: Loose condition
- **WHEN** the `if` of the deploy job or the comment job is not its exact text, for example with `always() ||` in front
- **THEN** the check fails

#### Scenario: Checkout
- **WHEN** a checkout has a `with` key other than `ref` and `persist-credentials`, or the ref of deploy or comment is not exactly `refs/heads/main`
- **THEN** the check fails

#### Scenario: Env
- **WHEN** an env name of deploy or comment is not `PAGES_*` or `GITHUB_TOKEN`, or an env value there reads a `github.event.pull_request` field other than `number` and `merged`
- **THEN** the check fails

#### Scenario: Shell in deploy
- **WHEN** a run block of deploy or comment has the word `sh`, `bash`, `node`, `tar`, `eval`, `source` or `git` outside a comment
- **THEN** the check fails, and `github`, `publish` and `GITHUB_OUTPUT` do not trigger it
