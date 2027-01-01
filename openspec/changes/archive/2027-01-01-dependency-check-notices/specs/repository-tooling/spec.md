## ADDED Requirements

### Requirement: H1.6 Dependency check
`tools/ci.sh` SHALL refuse a dependency with a licence not in the list of `deny.toml`, a known advisory, or a source other than crates.io and the kit's repository. The release gate SHALL install the pinned cargo-deny and always run the check.

Tests: `test_committed_list_passes_and_a_missing_licence_fails`, `test_unknown_sources_are_refused`, `test_every_exception_has_a_comment`, `test_gate_without_the_cargo_deny_step`, `test_cargo_deny_version_differs_from_the_pin`

#### Scenario: A licence is not in the list
- **WHEN** a dependency uses a licence that `deny.toml` does not allow
- **THEN** `tools/ci.sh` fails and the output names the licence

#### Scenario: cargo-deny is missing or has another version
- **WHEN** cargo-deny is not installed
- **THEN** `tools/ci.sh` skips the deny step with a note and goes on
- **WHEN** another version than the pinned one is installed
- **THEN** `tools/ci.sh` warns and still runs the check

#### Scenario: The release gate
- **WHEN** the gate of the release workflow has no step that runs `cargo deny check`, or installs another cargo-deny version than `tools/ci.sh` pins
- **THEN** `tools/check_release_workflow.py` fails

### Requirement: H1.7 Licence notices
Each release archive SHALL hold the file `THIRD-PARTY-NOTICES.txt`. The file SHALL name every crate of the program with its version, source and licence, SHALL give the licence texts, and SHALL be up to date with the lock file.

Tests: `test_union_of_targets_sorted_and_host_free`, `test_fallback_to_the_standard_text`, `test_fails_with_the_crate_name_when_no_text_exists`, `test_the_tracked_file_names_every_crate_of_the_tree`, `test_archive_without_the_notices_file`

#### Scenario: The file is out of date
- **WHEN** the tracked file differs from the file that `tools/notices.py` generates
- **THEN** `tools/ci.sh` fails and prints the command `just notices`

#### Scenario: Archive
- **WHEN** the dist plan is checked
- **THEN** the check fails for a plan in which an archive does not list the notices file as an asset
