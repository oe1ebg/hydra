# repository-tooling Specification

## Purpose

The checks that every change of this repository passes, on a developer machine and in a factory run: the deny
list, the guard against real radio data, the requirements, the Rust checks, and the pin of the kit.

## Requirements

### Requirement: H1.1 One check command
The repository SHALL have one command, `tools/ci.sh`, that runs every check, and `just ci` SHALL run that command.

Tests: no test (the command is the check)

#### Scenario: A check fails
- **WHEN** one check fails
- **THEN** `tools/ci.sh` stops with a non-zero exit code

#### Scenario: All checks pass
- **WHEN** every check passes or is skipped with a note
- **THEN** `tools/ci.sh` prints `all steps done` and exits with code 0

### Requirement: H1.2 Deny list
The deny-list check SHALL refuse a tracked line, or a line that a staged diff adds, that matches a pattern of the
deny list. The deny list SHALL NOT be stored in a tracked file.

Tests: no test (manual check with a sample list)

#### Scenario: A staged line matches
- **WHEN** the staged diff adds a line that matches a pattern in `HYDRA_DENY_LIST`
- **THEN** the pre-commit hook fails and prints the position without the text of the line

#### Scenario: The list is not set at a commit
- **WHEN** `HYDRA_DENY_LIST` is empty and the commit is not a factory gate commit
- **THEN** the pre-commit hook fails

### Requirement: H1.3 No radio data
The data guard SHALL refuse a tracked or staged file that is a radio image, a capture, vendor material or a
binary file of unknown kind.

Tests: no test (manual check with a generated binary file)

#### Scenario: A capture is staged
- **WHEN** a file with a capture extension is staged
- **THEN** the pre-commit hook fails and names the file

### Requirement: H1.4 Kit pin
Every rigpack crate SHALL come from one commit of the kit, named once in the workspace manifest, and the
build SHALL use the lock file as committed.

Tests: no test (`cargo` with `--locked` in `tools/ci.sh`)

#### Scenario: The lock file is out of date
- **WHEN** the manifest names a kit commit that the lock file does not hold
- **THEN** `tools/ci.sh` fails

### Requirement: H1.5 No radio in checks
The checks SHALL NOT open a USB device or a serial port.

Tests: no test

#### Scenario: A factory run
- **WHEN** a factory run executes `tools/ci.sh` without device access
- **THEN** no check fails because a device is missing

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
