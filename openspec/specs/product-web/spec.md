# product-web Specification

## Purpose

Show a vendor codeplug file or a saved image in the browser, on GitHub Pages, with no install. The page uses a wasm module
of the product, the views Overview and FindingsTable of the kit's `rigpack-ui` and a read-only product view for the
tables. It starts in the local view, the same object as `hydra show --json`, and one switch selects the shared view, the
same object as `hydra show --shared --json`. The file stays in the browser. The page opens no device, sends no frame and
has no editor or write path.

## Requirements

### Requirement: H14.1 Build for the browser
The pack and the wasm crate of the product SHALL build for the target `wasm32-unknown-unknown`. The pack's normal dependency on the kit IO crate SHALL NOT have the feature `usb`. Its dev-dependency SHALL keep `usb` and the kit's fake USB.

Tests: `the_pack_has_no_usb_feature_in_its_dependencies_and_keeps_it_for_its_tests`, and the step `browser target` of `tools/ci.sh`

#### Scenario: Browser check
- **WHEN** `cargo check -p hydra-pack --target wasm32-unknown-unknown --locked` and the same for `hydra-web-wasm` run
- **THEN** both pass

### Requirement: H14.2 Target in the toolchain and in the checks
`rust-toolchain.toml` SHALL list the target `wasm32-unknown-unknown`. `tools/ci.sh` SHALL check the pack and the wasm crate for it, and SHALL skip that step with a note when the target is not installed.

Tests: `the_toolchain_lists_the_browser_target`

#### Scenario: Target missing
- **WHEN** `tools/ci.sh` runs and the target is not installed
- **THEN** the step prints a skip note and the script still succeeds

### Requirement: H14.3 Opener in the product
The pack SHALL export no system opener. The product SHALL build the kit's opener from the pack's USB declaration. `radio-info` and `radio-read` SHALL open the radio only through it, and the product's `[dependencies]` SHALL keep the feature `usb`.

Tests: `the_pack_exports_no_system_opener_and_the_product_builds_it`, `the_product_keeps_the_usb_feature_in_its_dependencies`, `the_io_has_a_packet_opener`

#### Scenario: Opener
- **WHEN** the pack source and the product source are read
- **THEN** the pack holds no opener, and the product builds `UsbOpener::system` with `usb_settings()`

#### Scenario: No other change
- **WHEN** the tests of the pack and the product run
- **THEN** they pass with no change to what they assert

### Requirement: H14.4 Wasm function
The wasm crate of the product SHALL export exactly one function to the page, `show`. It SHALL take the bytes of one file and one flag `shared`, and return the JSON text with exactly the members `file` and `codeplug`: the value of `hydra show --json` with the flag off, of `hydra show --shared --json` with it on. A native function SHALL return the same value.

Tests: `the_function_gives_the_value_of_show_json_for_every_synthetic_file_in_both_audiences`

#### Scenario: Document module
- **WHEN** the product builds the local object and the shared object
- **THEN** both come from its document module, which the wasm crate includes by path

#### Scenario: Same value as show
- **WHEN** the function gets the bytes of each synthetic file that `show` accepts, with the flag off and with the flag on
- **THEN** its value equals the stdout JSON of `hydra show --json` and of `hydra show --shared --json` on the same file, also under another file name

### Requirement: H14.5 One module for show and the page
The file facts, the refusal texts and the build of the object SHALL be in one product module, with no file system access, that `show` also uses. The wasm crate SHALL include that module and the names module by path, SHALL hold no copy of the user names, and SHALL NOT depend on the kit's wasm binding.

Tests: `the_wasm_crate_holds_the_module_of_the_product_by_path_and_no_copy`, `the_wasm_crate_has_no_dependency_on_the_kit_wasm_binding`

#### Scenario: Sources
- **WHEN** the source files of the wasm crate are read
- **THEN** the crate has one source file, and the user names of the layouts and series are only in the product's names module

### Requirement: H14.6 Refusals and limit
For a file that `show` refuses, the function SHALL return an error object with exactly the members `code` and `message`, with the values of `hydra show --shared --json`. It SHALL refuse more than 64 MiB with the code `file_too_large`. No error SHALL hold a byte of the file.

Tests: `a_refused_file_gives_the_error_object_of_the_program`, `the_limit_is_64_mib`, `an_error_holds_no_byte_of_the_input`

#### Scenario: Limit
- **WHEN** the function gets 64 MiB plus one byte, and exactly 64 MiB
- **THEN** the first gives the code `file_too_large` and the second does not

#### Scenario: Refused file
- **WHEN** the function gets a damaged or unknown file
- **THEN** the error equals the `{code, message}` object of `hydra show --shared --json`

### Requirement: H14.8 File chooser and views
The page SHALL let a user choose one file with a file chooser that has no extension filter. It SHALL show the result with the views Overview and FindingsTable of `rigpack-ui` and the read-only product Tables view. In the shared view, the page SHALL show no table. Its controls SHALL be the file chooser, the switch and the example button and nothing else.

Tests: `has a file chooser without an extension filter`, `has only the file chooser, the switch and the example button as controls` (page tests)

#### Scenario: Saved image
- **WHEN** a user chooses a synthetic saved image and turns the switch on
- **THEN** the page has no table of `codeplug.tables` and shows the shared line and the line that the tables are left out of shared output

### Requirement: H14.9 Overview
Overview SHALL show the file name, the size, the file facts, the layout and the audience. When the document has no tables, it SHALL show the reason line of `show` for that audience. It SHALL show the shared line only in the shared view, and one line for each unknown-bytes entry with its place and length and no content.

Tests: `shows the reason line for a layout that has no tables and for one that is not known, in both views` (page tests)

#### Scenario: Vendor file
- **WHEN** a user chooses the synthetic vendor file with the second extension
- **THEN** both views show the file facts, the layout and `tables: none (the layout is not known)`

#### Scenario: Tables left out
- **WHEN** a user chooses a synthetic image of the layout with tables and turns the switch on
- **THEN** Overview shows `tables: left out of shared output`, and in the local view it shows no reason line

#### Scenario: Layout without tables
- **WHEN** a user chooses a synthetic image of a known layout without tables
- **THEN** both views show `tables: none (the layout has no tables)`

#### Scenario: Saved image of an unknown layout
- **WHEN** a user chooses the synthetic saved image whose deciding node is absent
- **THEN** neither view has a tables section, both show `tables: none (the layout is not known)`, the local view shows the private line, and the shared view shows the shared line

Test: `shows no tables and the reason line for a file whose layout is not known, in both views` (page tests)

### Requirement: H14.10 Findings and refusals
FindingsTable SHALL show the findings of the file and of the codeplug. A refusal SHALL show in Overview with its message and code.

Tests: `shows a vendor file with the second extension: facts, layout, reason line and each finding`, `shows the message and the code of a refusal` (page tests)

#### Scenario: Refusal
- **WHEN** a user chooses a file that the function refuses
- **THEN** Overview shows the message and the code

### Requirement: H14.11 No device, no write
The page SHALL open no device and send no frame (S1, S2, S3). It SHALL have no function that talks to a radio and no editor or write path. It SHALL NOT load the runtime code of `rigpack-js` or the kit's wasm binding, and it uses `rigpack-js` for types only.

Tests: `has no control that talks to a radio or edits`, `calls the built wasm module for one valid file and one refused file` (page tests)

#### Scenario: Controls
- **WHEN** the page shows a file
- **THEN** it has no control named Read, Write, Identify, Save, Undo or Edit

### Requirement: H14.12 No device API in the built page
The built page SHALL contain no access to `navigator.usb`, `navigator.serial`, `navigator.hid` or `navigator.bluetooth`, in the dot form, the optional chaining form or the bracket form. The generated binding of the wasm module SHALL export only the function `show`, which takes the bytes and the flag `shared`.

Tests: `test_each_form_of_a_device_call_fails`, `test_the_words_alone_pass`, `test_another_exported_function_fails`, `test_the_old_signature_without_the_flag_fails`

#### Scenario: Device call planted
- **WHEN** a built file holds `navigator?.usb` or another form
- **THEN** `tools/check_web_build.py built` fails

#### Scenario: Second function
- **WHEN** the binding exports a function besides `show`, or `show` has no flag
- **THEN** `tools/check_web_build.py binding` fails

### Requirement: H14.13 Content-Security-Policy
The built index page SHALL set a Content-Security-Policy whose `connect-src` is `'self'` only, so the file stays in the browser.

Tests: `test_a_connect_src_with_another_source_fails`, `test_a_missing_csp_fails`

#### Scenario: Other source planted
- **WHEN** the built page has a `connect-src` with another source
- **THEN** `tools/check_web_build.py built` fails

### Requirement: H14.14 Loads of the page
Every URL that the page loads (scripts, style sheets, the wasm module, fonts, images) SHALL be relative or of its own origin. Namespace and documentation URLs inside the framework's runtime code are not loads and are not checked.

Tests: `test_another_origin_in_an_attribute_fails`, `test_another_origin_in_a_load_of_the_wasm_module_fails`, `test_another_origin_in_a_style_sheet_fails`, `test_a_namespace_url_in_the_runtime_is_not_a_load`

#### Scenario: Other origin planted
- **WHEN** the built page holds a load from another origin
- **THEN** `tools/check_web_build.py built` fails

### Requirement: H14.15 Packages at the kit pin
`rigpack-js` and `rigpack-ui` SHALL be pnpm git dependencies on their package sub-paths at the kit commit that the workspace manifest pins for every rigpack crate. The pnpm workspace file SHALL allow only the build of `rigpack-js`, under its full specifier.

Tests: `test_a_package_file_with_another_commit_fails`, `test_a_workspace_file_with_another_commit_fails`, `test_two_allowed_builds_fail`, `the_kit_has_one_commit_in_the_workspace_and_in_the_page`

#### Scenario: Other commit
- **WHEN** a kit JS dependency of the page names a commit other than the kit commit of the workspace manifest
- **THEN** `tools/check_web_build.py pin` fails

### Requirement: H14.16 Lock file and dev tools
The page SHALL have a committed pnpm lock file, and the install SHALL use a frozen lock file. The dev tools SHALL be at exact versions, the ones that the kit's packages list.

Tests: `test_a_range_of_a_dev_tool_fails`, `test_a_missing_lock_file_fails`

#### Scenario: Range
- **WHEN** a dev tool of the page has a version range
- **THEN** `tools/check_web_build.py pin` fails

### Requirement: H14.17 Adapter: views only
The page SHALL mount only the kit views Overview and FindingsTable and the product's read-only Tables view. It SHALL mount no kit shell, ChannelGrid or EntryTable, and SHALL create no kit session. An adapter in the product SHALL build the `SessionState` for both audiences.

Tests: `builds the session state itself: a source file of the chosen bytes, facts, layout and audience` (`web/app/tests/adapter.test.ts`)

#### Scenario: State
- **WHEN** the adapter maps a local object and a shared object
- **THEN** each state has a source file of the chosen bytes, the facts, the layout and the audience, and no edit

### Requirement: H14.18 Adapter: findings
The adapter SHALL map each finding of the file and of the codeplug to a kit finding: severity `warning`, rule `file` or `codeplug`, a region from the module and node, offset `null`, the name as message and the name with hyphens as code. The code SHALL match the kit's pattern `^[a-z][a-z-]*[a-z]$`.

Tests: `maps the findings to findings of the kit: warning, rule, region, offset null, name as message`, `gives a code that matches the pattern of the kit` (adapter tests)

#### Scenario: Finding
- **WHEN** the adapter maps a finding `module_table_outside` at module 2 node 38
- **THEN** the kit finding has the code `module-table-outside`, rule `codeplug`, region `module 2 node 38` and offset `null`

### Requirement: H14.19 Adapter: notes, refusal and size
The adapter SHALL turn each unknown-bytes entry into a note of the input report, because no read-only kit view shows byte ranges without content. It SHALL set `infoError` for a refusal, and pass the chosen bytes as the source for the size.

Tests: `turns each unknown-bytes entry into a note with its place and length and no content`, `sets infoError for a refusal, with the message and the code`, `gives the reason line of the tables as show gives it`

#### Scenario: Refusal
- **WHEN** the adapter maps an error object
- **THEN** `infoError` holds the message and the code, and the source holds the chosen bytes

### Requirement: H14.20 Build and checks in tools/ci.sh
`tools/ci.sh` SHALL build the wasm package and the page, type-check the page, run the page tests and the checks of the built files, the binding, the pin and the workflow. It SHALL run the tests of the Pages scripts in its pages workflow step, and `just` SHALL have a recipe `pages-test` that runs them. It SHALL skip the web steps with a note when `pnpm` or `wasm-pack` is missing or Node is older than 26.

Tests: the steps `pages workflow`, `web checks` and `web page` of `tools/ci.sh`

#### Scenario: Tool missing
- **WHEN** `pnpm` or `wasm-pack` is not on the path
- **THEN** the step prints a skip note and the script still succeeds

### Requirement: H14.21 Recipe and build output
`just` SHALL have a recipe `web-build` that builds the page. The wasm package output, the built page and the installed packages of the page SHALL NOT be tracked.

Tests: `the_build_output_is_not_tracked`

#### Scenario: Ignore file
- **WHEN** `.gitignore` is read
- **THEN** it lists the wasm package output, the built page and `node_modules/`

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
The README SHALL have a section "Web app" that says the page is on the GitHub Pages site of this repository, where a reader finds its link, and the entries of the site: the index, `main/`, `pr/N/` and `release/TAG/`. It SHALL name the tables and the two views, and say that hidden values stay hidden. It SHALL write no Pages address. `docs/RELEASING.md` SHALL describe the release page.

Tests: `the_readme_has_the_web_app_section`, `the_pages_host_is_never_written_with_a_subdomain`

#### Scenario: Section
- **WHEN** the README is read
- **THEN** the section Web app names GitHub Pages, the About box, Deployments and the entries, and has no Pages address

#### Scenario: No subdomain of the Pages host
- **WHEN** the README, the Pages workflow, the Pages scripts and their tests, the web sources, the spec and its archived changes are scanned
- **THEN** none holds the Pages host with a subdomain

#### Scenario: Statements
- **WHEN** the README section is read
- **THEN** it names the four tables, the local view, the shared view and the switch, says that hidden values stay hidden in both views, that the file stays in the browser and that the page does not connect to a radio

### Requirement: H14.25 Second extension
The vendor-file generator SHALL write one synthetic plain container under the second extension of vendor files, with the bytes of the plain valid container, and list it in the MANIFEST with the kind `plain`. `show` and the wasm function SHALL give the same object for it.

Tests: `the_manifest_lists_exactly_the_files_of_the_directory`, `the_second_extension_gives_the_object_of_the_plain_container`

#### Scenario: Same object
- **WHEN** `hydra show --shared --json` and the function get the file
- **THEN** both give the same value, with the kind `plain`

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

### Requirement: H14.39 Audiences
The page SHALL start in the local view and SHALL have exactly one switch, labelled "For another person", that selects the shared view. No parameter, option or control SHALL reveal a hidden value. Secret and private values, the radio ID among them, SHALL stay hidden in both views (capability `secret-data`).

Tests: `starts in the local view with the tables, and the switch gives the shared view without tables`, `no_planted_pattern_shows_in_any_form`

#### Scenario: Switch
- **WHEN** a user chooses a file and then turns the switch on and off
- **THEN** the page shows the local object, then the shared object, then the local object again, for the same bytes

#### Scenario: Render options
- **WHEN** the product renders a file for either audience
- **THEN** `reveal_hidden` is off and `hide_unknown_content` is on

#### Scenario: Planted patterns
- **WHEN** the function gets synthetic images with planted patterns in hidden ranges and unknown bytes, in either audience, and a test writes a known pattern in memory into a hidden range of each image, and the pattern is in the input
- **THEN** no pattern shows in the value or in the page as text, hex or base64, and the control, which renders the image with the hidden marker off, finds the pattern

Test: `shows no planted pattern and no hex digit of a key in either view` (page tests, three images, each with its control)

### Requirement: H14.40 Tables view
A read-only product view SHALL show each member of `codeplug.tables` as one HTML table, with one row for each entry: its position, each decoded field, each mark, each unresolved reference and the status `unconfirmed`. The view SHALL walk the document and hold no list of table, field or node names. It SHALL have no edit control.

Tests: `shows every table of the local document with position, fields, marks and status`, `shows an extra table and an extra field with no change of the view`

#### Scenario: Tables of a saved image
- **WHEN** a user chooses a synthetic image of the layout with tables, in the local view
- **THEN** the page shows a table for each member of `codeplug.tables`, with a row for each entry

#### Scenario: Table that the pack adds
- **WHEN** the document has a table name and a field that no source file names
- **THEN** the view shows both with no change to the view

### Requirement: H14.41 Text rule
The page SHALL render every value from the document as text, never as raw HTML. A value under the key `hex`, a key that ends in `_hex` or the key `after_terminator` SHALL show as `[hex, N bytes]`, as in the text of `show` (H13.13). The kit's marker of a hidden value SHALL show as `[hidden]`.

Tests: `renders markup and control characters as text, never as an element`, `shows hex as a byte count and the hidden marker as [hidden]`

#### Scenario: Markup
- **WHEN** a value holds `<img src=x onerror=1>`
- **THEN** the page shows that text and has no `img` element

#### Scenario: Hex and marker
- **WHEN** a value under `tail_hex` has 2N hex digits, and another value is `{"redacted": true}`
- **THEN** the first shows as `[hex, N bytes]` with no hex digit in the page, and the second as `[hidden]`

### Requirement: H14.42 Private line
The local view SHALL show the line `note: this output is private: it holds names and contacts; the switch "For another person" makes output for another person`. The shared view SHALL show the shared line and not the private line.

Tests: `the intro and the private line fit the chosen view and name the switch, not a command flag` (page tests), `gives the private line and no left-out line in the local view` (adapter tests)

#### Scenario: Lines
- **WHEN** a user chooses a file, and then turns the switch on
- **THEN** the local view shows the private line once and not the shared line, and the shared view shows the shared line and not the private line

#### Scenario: Words of the line
- **WHEN** the local stderr line of `show` (H13.16) is compared with the private line
- **THEN** they differ only in `--shared`, which the page line replaces with `the switch "For another person"`

### Requirement: H14.43 Intro of the view
The intro paragraph of the page SHALL fit the chosen view and name the switch "For another person", not a command flag. Both texts say that the file stays in the browser and that the page does not connect to a radio.

Tests: `the intro and the private line fit the chosen view and name the switch, not a command flag` (page tests)

#### Scenario: Local view
- **WHEN** the page starts, or a user turns the switch off
- **THEN** the intro says `The view is local`, that it holds names and contacts, and that the switch gives the shared view, which leaves names, numbers and contacts out

#### Scenario: Shared view
- **WHEN** a user turns the switch on
- **THEN** the intro says `The view is shared`, that names, numbers and contacts are left out, and that turning off the switch gives the local view; no text of the page holds `--shared`

### Requirement: H14.44 Texts of the product on the page
Every text that the page copies from the product SHALL equal the product's text: the shared line, the three reason lines, the private line and the rule of the hex keys with its form `[hex, N bytes]`. Tests SHALL take the expected value from the product, not from a literal.

Tests: `the_adapter_of_the_page_has_the_texts_of_the_product`, `the_hex_key_rule_of_the_product_gives_the_table_of_probes`

#### Scenario: Text of the product changes
- **WHEN** the product's shared line, a reason line, the local stderr line or the hex-key rule changes and the adapter does not
- **THEN** the test fails

#### Scenario: Hex-key rule
- **WHEN** the rule of the adapter changes and the rule of the product does not, or the reverse
- **THEN** the page-side test or the Rust test fails, because both check the one table of probe keys

Tests: `the_hex_key_rule_of_the_product_gives_the_table_of_probes` (Rust) and `gives the table of probe keys that the product gives, and the form of a hex value` (adapter tests) read the table `web/app/tests/hex-key-probes.json`; the adapter test uses the exported `isHexKey` and `inlineText`

### Requirement: H14.45 Example button
The page SHALL have one native `<button type="button">` named `Show an example file`, after the switch. A press SHALL show the example bytes as a chosen file named `generated-example.sample`, by the same update: the same `show` function, flag and views.

Tests: `the example button shows the example through the same function as a chosen file`, `the example shows the tables in the local view and the shared line in the shared view` (page tests)

#### Scenario: Press and switch
- **WHEN** a user presses the button, turns the switch on, and turns it off
- **THEN** the page shows the tables and the private line, then no table and the shared line, then the tables again

### Requirement: H14.46 Example file
The example SHALL be the synthetic conformance sample of the tables directory case. The page SHALL reference it from its place as a build-time asset, with no second copy in the tree, and SHALL NOT inline it as a `data:` URL. The page SHALL load it with one fetch of a relative URL, only after the button is pressed, and SHALL make no other request.

Tests: `the example makes one request to the own origin and none before the button is pressed` (page tests); the built-file check of the CI script

#### Scenario: Request
- **WHEN** the page is rendered, and then a user presses the button
- **THEN** fetch has no call before the press and one call after it, to the origin of the page

### Requirement: H14.47 Example notice
While the example bytes are shown, the page SHALL show `This is a generated example file. It is not from a radio and it is not your file.` after the controls, in both views. A press SHALL clear the file chooser. The later action SHALL win: an older result SHALL change no state. The example state SHALL be set only after the update has succeeded; a failed update SHALL show the failure text and no notice. A failed load SHALL show `The page could not load the example file.`


#### Scenario: Chosen file
- **WHEN** the example is shown and a user chooses a file
- **THEN** the notice is gone

#### Scenario: Intro
- **WHEN** the example is shown
- **THEN** the intro is still the first paragraph of main

#### Scenario: Failed load
- **WHEN** the fetch of the example fails
- **THEN** the page shows the alert text, no Overview, no tables and no notice

#### Scenario: Later action
- **WHEN** a user chooses a file while the example loads, or presses the button while a file is read
- **THEN** the later action is shown, and the earlier result is dropped

#### Scenario: Failed show
- **WHEN** the example loads but the update fails
- **THEN** the page shows the failure text and no notice

Tests: `the example shows the notice that it is generated, and a chosen file removes it`, `a failed load of the example shows a message and no document`, `a file chosen while the example loads stays on the page`, `the notice is never shown over a chosen file`, `a failed show of the example shows the failure and no notice`, `pressing the example button clears the file chooser` (page tests)
