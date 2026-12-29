## MODIFIED Requirements

### Requirement: H13.1 Program
A new workspace member SHALL build the binary `hydra` with the kit's command line layer at the pinned kit commit. `hydra --help` and `hydra --version` SHALL work without a radio, open no device and exit with 0. The help SHALL list `radio-info`, `show` and `radio-read`. No other dependency SHALL be added.

Tests: `help_and_version_work_without_a_radio`, `the_help_lists_the_three_commands_and_says_that_ctrl_c_waits`

#### Scenario: Help and version
- **WHEN** `hydra --help` and `hydra --version` run
- **THEN** the help lists radio-info, show and radio-read, the version prints the name and the version, and both exit with 0

## ADDED Requirements

### Requirement: H13.19 Command radio-read
The program SHALL add the subcommand `radio-read` as a kit extension. It SHALL take OUT, `--allow-untested-model`, `--keep-packed` and the kit's `--json`, and SHALL NOT be offered over MCP. A usage error SHALL exit with 2 and open no device. The built-in radio commands of the kit SHALL stay closed (H13.3).

Tests: `the_help_lists_the_three_commands_and_says_that_ctrl_c_waits`, `radio_read_is_not_offered_over_mcp`, `an_existing_out_and_a_usage_error_open_no_device`

#### Scenario: Usage error
- **WHEN** `radio-read` gets no OUT, an extra argument or an unknown option
- **THEN** the exit code is 2 and the fake opener records no open call

#### Scenario: No MCP tool
- **WHEN** the tool tier of `radio-read` is asked
- **THEN** it is not offered

### Requirement: H13.20 Output and exit codes of radio-read
Progress SHALL go to stderr and a good read SHALL exit with 0. A driver error SHALL exit with the kit's code, as the kit's error object on stdout with `--json` and on stderr otherwise. A refusal for the family or the status SHALL exit with 4, and an image that is not good with 1. Text-mode errors SHALL leave stdout empty.

Tests: `a_failed_run_saves_nothing_and_exits_with_the_kits_code`, `an_untested_model_without_the_flag_is_refused_with_the_kit_style_error`

#### Scenario: Driver error
- **WHEN** the radio fails at the enter step
- **THEN** the exit code is the kit's, nothing goes to stdout in text mode, and the error on stderr names the step and the password hint
