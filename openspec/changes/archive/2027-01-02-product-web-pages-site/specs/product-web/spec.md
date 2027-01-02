## MODIFIED Requirements

### Requirement: H14.20 Build and checks in tools/ci.sh
`tools/ci.sh` SHALL build the wasm package and the page, type-check the page, run the page tests and the checks of the built files, the binding, the pin and the workflow. It SHALL run the tests of the Pages scripts in its pages workflow step, and `just` SHALL have a recipe `pages-test` that runs them. It SHALL skip the web steps with a note when `pnpm` or `wasm-pack` is missing or Node is older than 26.

Tests: the steps `pages workflow`, `web checks` and `web page` of `tools/ci.sh`

#### Scenario: Tool missing
- **WHEN** `pnpm` or `wasm-pack` is not on the path
- **THEN** the step prints a skip note and the script still succeeds

### Requirement: H14.22 Pages workflow actions
The Pages workflow SHALL use no official Pages deploy action. Every action SHALL be an `actions/*` action, pinned to a full commit SHA with its tag as a comment, at a SHA that a workflow of this repository already uses. It SHALL set Node 26 or newer and install pnpm 12.15.0 and wasm-pack 0.15.0.

Tests: `PagesWorkflowTest` (`test_a_tag_reference_fails`, `test_a_sha_that_is_not_known_fails`, `test_the_official_pages_actions_fail`)

#### Scenario: Tag reference
- **WHEN** an action is referenced by a tag, or is an official Pages action
- **THEN** `tools/check_pages_workflow.py` fails

#### Scenario: Known actions
- **WHEN** the workflow uses `checkout` v6.1.0, `setup-node` v7.2.0, `upload-artifact` v7.0.2 or `download-artifact` v8.0.2 at its known SHA
- **THEN** the check passes

### Requirement: H14.23 Pages workflow permissions
The workflow SHALL have no top-level permissions, no `pull_request_target` and no secret. Every job SHALL have its own permissions: build `contents: read`, deploy `contents: write` and `pull-requests: write`, comment `contents: read` and `pull-requests: write`. No job SHALL have an environment. The job token SHALL appear only in the deploy and comment jobs.

Tests: `PagesWorkflowTest` (`test_a_job_without_permissions_fails`, `test_a_secret_fails`)

#### Scenario: Secret
- **WHEN** the workflow uses a secret, or a job has a permission that is not its own
- **THEN** `tools/check_pages_workflow.py` fails

#### Scenario: Build checkout
- **WHEN** a checkout in the build job does not set `persist-credentials: false`
- **THEN** `tools/check_pages_workflow.py` fails

### Requirement: H14.24 README
The README SHALL have a section "Web app" that says the page is on the GitHub Pages site of this repository, where a reader finds its link (the About box and Deployments) and the entries of the site: the index, `main/`, `pr/N/` and `release/TAG/`. It SHALL write no Pages address. `docs/RELEASING.md` SHALL have one paragraph on the release page.

Tests: `the_readme_has_the_web_app_section`, `the_pages_host_is_never_written_with_a_subdomain`

#### Scenario: Section
- **WHEN** the README is read
- **THEN** the section Web app names GitHub Pages, the About box, Deployments and the entries, has no Pages address and has the statements

#### Scenario: No subdomain of the Pages host
- **WHEN** the README, the Pages workflow, the Pages scripts and their tests, the web sources, the spec and its archived changes are scanned
- **THEN** none holds the Pages host with a subdomain

#### Scenario: Statements
- **WHEN** the README section is read
- **THEN** it says the page shows the shared view only, with no decoded table, that the file stays in the browser and that the page does not connect to a radio

## ADDED Requirements

### Requirement: H14.26 Triggers and concurrency
The workflow SHALL run on `pull_request`, a push to main, `release`, `workflow_run` of Release, `workflow_dispatch` and a daily schedule, each with the listed types, and on nothing else. Concurrency SHALL be one group for each entry, and no group SHALL cancel a run. The deploy and comment jobs SHALL skip a fork pull request and a Dependabot pull request.

Tests: `test_each_missing_or_other_trigger_fails`, `test_a_cancelling_concurrency_fails`

#### Scenario: Fork pull request
- **WHEN** a pull request comes from a fork
- **THEN** the build job runs and the deploy job and the comment job are skipped

#### Scenario: workflow_run
- **WHEN** the path for `workflow_run` runs
- **THEN** it runs only for a successful Release run that a push started, reads only the tag name, the event and the conclusion of that run, and downloads no artifact of it

### Requirement: H14.27 No text of a pull request in a command
No `run:` block SHALL contain a `${{ }}` expression. Text that a pull request, a tag or a release controls SHALL reach a step only through `env:`. The preview folder SHALL be `pr/N` with N from `github.event.pull_request.number` only.

Tests: `test_an_expression_in_a_run_block_fails`, `test_the_same_expression_under_env_passes`, `test_a_number_from_another_source_fails`, `test_the_command_refuses_a_bad_number_and_writes_no_operation`

#### Scenario: Planted title
- **WHEN** a run block holds `${{ github.event.pull_request.title }}`
- **THEN** `tools/check_pages_workflow.py` fails

#### Scenario: Bad number
- **WHEN** the plan script gets a number that is not a positive decimal integer
- **THEN** it exits with a non-zero code and writes no operation

### Requirement: H14.28 Deploy job and artifact
Every job with the token SHALL check out the default branch and run only its scripts, with no install or code from the artifact. Without the publish scripts on the default branch, the deploy job SHALL push nothing and end with a note. The build job SHALL pack the page into one tar archive, which the publish script unpacks as data.

Tests: `UnpackTest`, `test_a_device_api_call_in_the_artifact_publishes_nothing`, `test_a_deploy_checkout_with_a_ref_of_the_pull_request_fails`

#### Scenario: Link in the archive
- **WHEN** the archive holds a symbolic link, a hard link, a device or a FIFO
- **THEN** the script refuses the archive and writes no file

#### Scenario: Unsafe member
- **WHEN** the archive holds a member that is not a regular file or a directory, an absolute path, a path with `..`, or too many files or bytes
- **THEN** the script refuses the whole archive before it writes a file

#### Scenario: Check before publish
- **WHEN** `tools/check_web_build.py built` of the default branch fails on the unpacked tree
- **THEN** the script publishes nothing

### Requirement: H14.29 Plan of the operations
A plan script SHALL turn the event into a list of operations, each a put or a remove of exactly one entry: open, reopen and a new commit give a put of `pr/N`; close and merge a remove; a push to main a put of `main`; a published release a put of `release/TAG`, a deleted release a remove; the daily run a remove for each `pr/N` whose pull request is not open.

Tests: `PlanTest`

#### Scenario: Merge
- **WHEN** a pull request is closed by a merge
- **THEN** the plan is one remove of its `pr/N`

#### Scenario: Environment only
- **WHEN** the plan script reads text under the control of a pull request
- **THEN** it reads it only from the environment or a data file

### Requirement: H14.30 Publish to gh-pages
A publish script SHALL apply operations to `gh-pages` through plain git as one orphan commit that keeps every entry the operation does not name and holds the index and `.nojekyll` in the root. The push SHALL name the commit it replaces with `--force-with-lease=gh-pages:<commit>`, never a bare force. The first publish SHALL work when `gh-pages` does not exist.

Tests: `PublishTest`, `test_a_bare_force_push_fails`, `test_a_script_with_a_bare_force_fails`

#### Scenario: Lost race
- **WHEN** another publish changes `gh-pages` between the fetch and the push
- **THEN** the script applies its operation on the new state and the other entry survives

#### Scenario: Refused push
- **WHEN** the push is refused
- **THEN** the script fetches, applies the operation again on the new state and retries a bounded number of times

### Requirement: H14.31 Index
An index script SHALL generate the root `index.html` with a relative link to every entry and to nothing else. Entry names SHALL be HTML-escaped. The index SHALL carry a Content-Security-Policy whose `connect-src` is `'self'` only and SHALL load nothing from another origin.

Tests: `IndexTest`

#### Scenario: Entries
- **WHEN** an entry is put, replaced or removed
- **THEN** the index lists exactly the entries of the tree

### Requirement: H14.32 Release pages
A release folder SHALL be `release/TAG` only when TAG matches the version-tag pattern of the Release workflow. An existing `release/TAG` SHALL never be replaced: the plan skips it, and the publish script refuses a put on it, also in a retry. A draft release SHALL get no page. Only the newest three published releases SHALL keep a page.

Tests: `PlanTest`, `test_an_existing_release_page_is_never_replaced`, `test_a_build_step_without_the_guard_fails`

#### Scenario: Fourth release
- **WHEN** a fourth release is published
- **THEN** the plan removes the page of the oldest one

#### Scenario: Checkout by tag
- **WHEN** the build job builds a release
- **THEN** it checks out `refs/tags/TAG`, and a tag whose tree has no `web/app` gets no page and no failure

### Requirement: H14.33 Removal and finder
Removal of `pr/N` SHALL run on a closed pull request of this repository and in the daily run, with scripts of the default branch only. The daily run SHALL also remove the pages of releases that are gone or older than the newest three. A finder script SHALL list the releases among the newest three that the site has no page for. The daily run SHALL report them and build nothing.

Tests: `test_the_daily_run_removes_closed_previews_and_gone_releases_and_keeps_the_rest`, `MissingTest`

#### Scenario: Daily run
- **WHEN** the daily run finds a preview whose pull request is closed
- **THEN** it removes that preview and keeps `main/` and the open previews

### Requirement: H14.34 Comment
A pull request from this repository SHALL get one comment, found by a hidden marker and updated in place. It SHALL give the link to the preview, say when the preview was removed and say when the build failed. The link SHALL be built at run time from the repository owner and name. No tracked file SHALL hold the Pages address with a subdomain. The comment SHALL hold no text under the control of a pull request, and such text SHALL never reach a command line.

Tests: `CommentTest`

#### Scenario: Second write
- **WHEN** the comment is written twice for one pull request
- **THEN** the second write updates the first comment

### Requirement: H14.35 Size limit
The publish script SHALL refuse a tree larger than the size limit: the optional variable `PAGES_SIZE_LIMIT_MB`, read only in the env of the deploy job, or 900 MiB. When the site is full, the script SHALL push nothing, exit with the code 3 and write a message of entry names and sizes, which the comment carries.

Tests: `test_a_full_site_pushes_nothing_and_writes_a_message_of_names_and_sizes`, `test_the_size_limit_has_a_default_and_takes_only_a_positive_integer`

#### Scenario: Full site
- **WHEN** a put would make the tree larger than the limit
- **THEN** the exit code is 3 and no commit is pushed

#### Scenario: Bad value
- **WHEN** the variable is not a positive decimal integer
- **THEN** the default limit applies

### Requirement: H14.36 No origin storage in the built page
The built page SHALL keep nothing in origin storage. `tools/check_web_build.py built` SHALL fail when a built file uses `localStorage`, `sessionStorage`, `indexedDB`, `document.cookie`, the Cache API or a service worker registration, in the dot, optional-chaining or bracket form.

Tests: `test_each_form_of_origin_storage_fails`, `test_origin_storage_in_a_html_file_and_in_the_wasm_module_fails`, `test_the_storage_words_alone_pass`

#### Scenario: Storage planted
- **WHEN** a built file holds `window.localStorage`
- **THEN** the check of the built page fails
