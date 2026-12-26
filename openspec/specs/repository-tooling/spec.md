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
