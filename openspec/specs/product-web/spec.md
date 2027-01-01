# product-web Specification

## Purpose

Show a vendor codeplug file or a saved image in the browser, on GitHub Pages, with no install. The page uses a wasm module
of the product and the views Overview and FindingsTable of the kit's `rigpack-ui`. It shows the shared view only: the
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
The wasm crate of the product (`web/wasm`, a workspace member) SHALL export exactly one function to the page. It SHALL take the bytes of one file and return the JSON text of `hydra show --shared --json` for those bytes, with exactly the members `file` and `codeplug`. The file kind SHALL come from the content. A native function SHALL return the same value.

Tests: `the_function_gives_the_value_of_show_shared_json_for_every_synthetic_file`, `the_function_takes_no_file_name_and_no_option`

#### Scenario: Same value as show
- **WHEN** the function gets the bytes of each synthetic file that `show` accepts
- **THEN** its value equals the stdout JSON of `hydra show --shared --json` on the same file, also under another file name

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

### Requirement: H14.7 Shared view only
The wasm crate and the page SHALL have only the shared view. No parameter, option or control SHALL select the local audience or reveal a hidden value. Secret and private values, the radio ID among them, SHALL stay hidden as in `hydra show --shared` (capability `secret-data`).

Tests: `no_planted_pattern_shows_in_any_form`, `the_function_takes_no_file_name_and_no_option`

#### Scenario: Planted patterns
- **WHEN** the function gets synthetic images with planted patterns in hidden ranges and unknown bytes
- **THEN** no pattern shows in the output as text, hex or base64

### Requirement: H14.8 File chooser and views
The page SHALL let a user choose one file with a file chooser that has no extension filter. It SHALL show the result with the views Overview and FindingsTable of `rigpack-ui`, not with a product view that walks the document. The page SHALL promise no decoded table.

Tests: `has a file chooser without an extension filter`, `shows a saved image with the layout that has tables, and the reason that they are left out` (page tests in `web/app/tests/page.test.ts`)

#### Scenario: Saved image
- **WHEN** a user chooses a synthetic saved image
- **THEN** the views show its facts and layout, and the line that the tables are left out of shared output

### Requirement: H14.9 Overview
Overview SHALL show the file name, the size, the file facts, the layout and the audience. It SHALL also show the notes: the shared line, the reason line for the tables as `hydra show --shared` gives it, and one line for each unknown-bytes entry with its place and length and no content.

Tests: `shows a vendor file with the second extension: facts, layout, reason line and each finding`, `shows an unknown-bytes entry by place and length and no content` (page tests)

#### Scenario: Vendor file
- **WHEN** a user chooses the synthetic vendor file with the second extension
- **THEN** Overview shows the file facts, the layout and the reason line for the tables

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
The built page SHALL contain no access to `navigator.usb`, `navigator.serial`, `navigator.hid` or `navigator.bluetooth`, in the dot form, the optional chaining form or the bracket form. The generated binding of the wasm module SHALL export only the function `show`.

Tests: `test_each_form_of_a_device_call_fails`, `test_the_words_alone_pass`, `test_another_exported_function_fails`

#### Scenario: Device call planted
- **WHEN** a built file holds `navigator?.usb` or another form
- **THEN** `tools/check_web_build.py built` fails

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
The page SHALL mount only the views Overview and FindingsTable, because every kit shell offers the radio Read entry and edit controls. An adapter in the product SHALL build the `SessionState` that the views read, and the page SHALL create no kit session, because the kit session has no shared audience.

Tests: `builds the session state itself: a source file of the chosen bytes, facts, layout and audience` (`web/app/tests/adapter.test.ts`)

#### Scenario: State
- **WHEN** the adapter maps an object of a file
- **THEN** the state has a source file of the chosen bytes, the facts, the layout and the audience, and no edit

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
`tools/ci.sh` SHALL build the wasm package and the page, type-check the page, run the page tests and the checks of the built files, the binding, the pin and the workflow. It SHALL skip the web steps with a note when `pnpm` or `wasm-pack` is missing or Node is older than 26.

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
A Pages workflow SHALL build the page and deploy it on a push to main with the official actions `configure-pages` v6.0.0, `upload-pages-artifact` v5.0.1 and `deploy-pages` v5.0.1, each pinned to a full commit SHA with the tag as a comment. It SHALL set Node 26 or newer with `setup-node` v7.2.0, and install pnpm 12.15.0 and wasm-pack 0.15.0.

Tests: `test_the_workflow_of_the_repository_passes`, `test_a_tag_reference_fails`, `test_a_short_sha_fails`, `test_an_old_node_fails`

#### Scenario: Tag reference
- **WHEN** an action is referenced by a tag
- **THEN** `tools/check_pages_workflow.py` fails

### Requirement: H14.23 Pages workflow permissions
The build job SHALL have only `contents: read`. The deploy job SHALL have only `pages: write` and `id-token: write`, the environment `github-pages`, and run only on a push to main. The workflow SHALL reference no secret and deploy through no REST API call.

Tests: `test_a_secret_fails`, `test_a_missing_environment_fails`, `test_extra_permissions_fail`, `test_a_missing_push_condition_fails`, `test_a_rest_call_in_a_run_step_fails`

#### Scenario: Secret
- **WHEN** the workflow uses a secret or has a deploy job without the environment
- **THEN** `tools/check_pages_workflow.py` fails

### Requirement: H14.24 README
The README SHALL have a section "Web app" that says the page is on the GitHub Pages site of this repository and where a reader finds its link: the About box of the repository and its Deployments. It SHALL write no Pages address. It SHALL say that the page shows the shared view only, with no decoded table, that the file stays in the browser and that the page does not connect to a radio.

Tests: `the_readme_has_the_web_app_section`, `the_pages_host_is_never_written_with_a_subdomain`

#### Scenario: Section
- **WHEN** the README is read
- **THEN** the section Web app names GitHub Pages, the About box and Deployments, has no Pages address and has the statements

#### Scenario: No subdomain of the Pages host
- **WHEN** the README, the Pages workflow, the web sources, the spec and its archived changes are scanned
- **THEN** none holds the Pages host with a subdomain

### Requirement: H14.25 Second extension
The vendor-file generator SHALL write one synthetic plain container under the second extension of vendor files, with the bytes of the plain valid container, and list it in the MANIFEST with the kind `plain`. `show` and the wasm function SHALL give the same object for it.

Tests: `the_manifest_lists_exactly_the_files_of_the_directory`, `the_second_extension_gives_the_object_of_the_plain_container`

#### Scenario: Same object
- **WHEN** `hydra show --shared --json` and the function get the file
- **THEN** both give the same value, with the kind `plain`
