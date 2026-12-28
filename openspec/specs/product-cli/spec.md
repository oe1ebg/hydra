# product-cli Specification

## Purpose

The program `hydra`, built from the kit's command line layer. It has one read-only radio command, `radio-info`, that
shows the identity of the connected radio. The product has no radio of its own in the kit's sense and an empty kit,
so no built-in radio command reaches a device and no built-in file command decodes an image. One kit gap stays open:
an error of `capture export` can show a part of an image (H13.3). Private identity values never reach the output
(capabilities `radio-identity` and `secret-data`).

## Requirements

### Requirement: H13.1 Program
A new workspace member SHALL build the binary `hydra` with the kit's command line layer at the pinned kit commit. `hydra --help` and `hydra --version` SHALL work without a radio, open no USB device and exit with 0. No other new dependency SHALL be added.

Tests: `help_and_version_work_without_a_radio`, `the_binary_is_named_hydra_and_the_kit_crates_share_one_revision`

#### Scenario: Help and version
- **WHEN** `hydra --help` and `hydra --version` run
- **THEN** the help lists radio-info, the version prints the name and the version, and both exit with 0

### Requirement: H13.2 Command
The program SHALL add the read-only subcommand `radio-info` as a kit extension. It SHALL take no argument except the kit's global `--json`, SHALL call the pack's identify function with the pack's opener and SHALL NOT be offered over MCP. The kit reserves the name `identify`, and the built-in identify cannot show the family or the status.

Tests: `radio_info_takes_no_argument_and_a_usage_error_is_exit_2`, `radio_info_is_not_offered_over_mcp`, `radio_info_shows_the_identity_as_four_lines`

#### Scenario: Usage error
- **WHEN** `radio-info` gets an extra argument or option
- **THEN** the exit code is 2 and no frame is sent

#### Scenario: No MCP tool
- **WHEN** the tool list of the `mcp` subcommand is read
- **THEN** it does not contain radio-info

### Requirement: H13.3 No built-in radio access
The product's radio list SHALL be empty, so every built-in radio command (identify, read, write, restore and the rest) SHALL refuse before it opens a device. The product's kit SHALL hold no file format, so no built-in file command decodes an image. One kit gap breaks the rules of secret-data: the scenario "Kit gap in capture export".

Tests: `the_built_in_radio_commands_refuse_before_they_open_a_device`, `the_kit_holds_no_pack_so_no_file_command_decodes_an_image`

#### Scenario: Built-in commands
- **WHEN** the built-in identify, read, write or restore runs
- **THEN** it gives a refusal and the fake opener records no open call

#### Scenario: Kit gap in capture export
- **WHEN** the built-in `capture export`, or its MCP tool, gets a file that is not a capture, for example an image
- **THEN** the kit's error text quotes a part of the file, which can hold private values; the product cannot replace or switch off a built-in command, so this is reported and not worked around

### Requirement: H13.4 Output
Text output SHALL have one line each for model, firmware, family and model status. With `--json` the output SHALL be one object with exactly these four members, and firmware null if not known. The result SHALL go to stdout and an error to stderr, but with `--json` an error SHALL be the kit's error object on stdout.

Tests: `radio_info_shows_the_identity_as_four_lines`, `the_json_output_is_one_object_with_four_members`

#### Scenario: Text and JSON
- **WHEN** a synthetic identity is shown in both modes
- **THEN** the text has exactly four lines, and the JSON parses as one object with exactly four members

#### Scenario: Error
- **WHEN** the run fails
- **THEN** the text mode writes nothing to stdout, and `--json` writes the kit's error object to stdout

### Requirement: H13.5 Exit codes
`radio-info` SHALL exit with 0 for an identity, also when the family is not known or the status is not verified. A usage error SHALL give 2. A driver error SHALL give the code that the kit's exit table returns for it.

Tests: `an_identity_that_is_not_verified_or_has_no_family_exits_with_0`, `the_exit_code_of_a_driver_error_is_the_kits_code_for_it`, `a_failed_run_exits_with_the_kits_code_of_the_error`

#### Scenario: Codes
- **WHEN** an identity has an unknown family and status, a timeout or a status error ends the run, or the arguments are wrong
- **THEN** the exit codes are 0, the kit's code for that error, and 2

### Requirement: H13.6 Devices
`radio-info` SHALL open the radio only through the kit's opener with the pack's USB declaration. The opener SHALL refuse, with its reason and with no frame, in these cases: no device, more than one device, an unlisted product id, the firmware-loader mode and a layout mismatch.

Tests: `the_opener_refuses_with_its_reason_and_no_frame`, `a_refusal_of_the_opener_goes_to_stderr_with_a_non_zero_exit`

#### Scenario: Refused devices
- **WHEN** one of the five cases is present
- **THEN** the identify function returns the opener's refusal, the fake USB records no OUT transfer, and the program writes the refusal to stderr (or the error object to stdout with `--json`) and exits with a non-zero code
