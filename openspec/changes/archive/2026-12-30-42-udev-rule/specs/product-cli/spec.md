## ADDED Requirements

### Requirement: H13.26 Command udev-rule
The program SHALL add the read-only subcommand `udev-rule` as a kit extension. It SHALL print the Linux device permission rule for the USB device of a supported radio. It SHALL take no argument except the kit's global `--json`, SHALL NOT be offered over MCP and SHALL NOT open the radio.

Tests: `the_help_uses_the_user_words_and_the_command_is_not_offered_over_mcp`

#### Scenario: Help and MCP
- **WHEN** the help of `udev-rule` is shown and the tool list of the `mcp` subcommand is read
- **THEN** the help is `Print the Linux device permission rule that gives your user access to the radio (prints only; writes no file)` with no phrase of H13.22, and the tool list does not contain udev-rule

### Requirement: H13.27 Output and exit codes of udev-rule
In text mode, stdout SHALL be the rule file byte for byte and stderr SHALL be empty. With `--json`, stdout SHALL be one object with exactly the members `name` and `text`. The command SHALL NOT open a USB device, send a frame or write a file.

Tests: `the_text_output_is_the_rule_file_and_no_device_is_touched`, `the_json_output_is_one_object_with_name_and_text`, `an_extra_argument_or_option_is_a_usage_error`, `the_command_writes_no_file`

#### Scenario: Text and JSON
- **WHEN** `udev-rule` runs with no radio, in text mode and with `--json`
- **THEN** the exit code is 0, the output is the file or the object with the file name and the content, and the fake USB records no open and no transfer

#### Scenario: Usage error
- **WHEN** `udev-rule` gets an extra argument or option
- **THEN** the exit code is 2 and no device is opened

### Requirement: H13.28 One source for the rule
The rule SHALL be in one tracked file in the folder for Linux packaging, and the command SHALL embed it at build time. The product source SHALL hold no second copy of the rule or of the USB ids. Each release archive SHALL hold the file.

Tests: `the_product_source_holds_the_rule_only_through_the_embed`, `the_dist_configuration_includes_the_rule_file`, `test_archive_without_the_rule_file`

#### Scenario: Embed
- **WHEN** the output of the command is compared with the file
- **THEN** they are equal byte for byte

#### Scenario: Archive
- **WHEN** the dist plan is checked
- **THEN** the check fails for a plan in which an archive does not list the file as an asset, and passes when all four archives list it

### Requirement: H13.29 What the rule matches
Each line of the rule SHALL match a USB device by vendor id and product id and SHALL add the tag `uaccess`. There SHALL be one line for each product id of the pack's USB declaration, and no other id. The rule SHALL hold no group, MODE, OWNER or RUN key.

Tests: `the_rule_holds_exactly_the_ids_of_the_pack_declaration`, `the_file_name_sorts_before_the_late_seat_rules`

#### Scenario: Ids
- **WHEN** the ids of the rule are compared with the pack's USB declaration
- **THEN** the sets are equal as four lowercase hex digits, and the firmware-loader ids and the unlisted product id do not occur

#### Scenario: File name
- **WHEN** the file name of the rule is read
- **THEN** it ends with `.rules`, sorts before `73-seat-late.rules` and starts with a number of 70 or lower

### Requirement: H13.30 README Linux step
The README SHALL have a Linux section with the steps to install the rule, and it SHALL NOT use the phrases of H13.22.

Tests: `the_readme_has_the_linux_steps_in_order`

#### Scenario: Steps
- **WHEN** the README is read
- **THEN** the steps are in this order: print the rule with `hydra udev-rule` or copy the file from the archive, put it into `/etc/udev/rules.d/` with the same file name, run `udevadm control --reload-rules`, run `udevadm trigger` or connect the radio again, and check with `hydra radio-info`
- **AND** it says that the user must keep the file name, that the rule gives access to the user at the seat with no group and no root for hydra, and that it is not tested yet on Linux with a radio

## MODIFIED Requirements

### Requirement: H13.1 Program
A new workspace member SHALL build the binary `hydra` with the kit's command line layer at the pinned kit commit. `hydra --help` and `hydra --version` SHALL work without a radio, open no device and exit with 0. The help SHALL list `radio-info`, `show`, `radio-read` and `udev-rule`. No other dependency SHALL be added.

Tests: `help_and_version_work_without_a_radio`, `the_help_lists_the_four_commands_and_says_that_ctrl_c_waits`

#### Scenario: Help and version
- **WHEN** `hydra --help` and `hydra --version` run
- **THEN** the help lists radio-info, show, radio-read and udev-rule, the version prints the name and the version, and both exit with 0

### Requirement: H13.23 Help texts
The help texts of `radio-info`, `radio-read` and `udev-rule` SHALL use the words of H13.21. They SHALL NOT name families or frames, and only the help of `--keep-packed` SHALL name the packed stream. The help of `show` stays.

Tests: `the_help_of_radio_read_uses_the_user_words`, `the_help_and_the_output_use_the_user_words`, `the_help_lists_the_four_commands_and_says_that_ctrl_c_waits`, `the_help_uses_the_user_words_and_the_command_is_not_offered_over_mcp`

#### Scenario: Texts
- **WHEN** the help of each command is shown
- **THEN** `radio-info` says `Show the connected radio: name, model text, series, firmware and status (read-only)`
- **AND** `radio-read` says `Read the codeplug of the connected radio and save it to OUT (read-only; Ctrl-C waits for the radio and then stops the read)`; OUT says `The new file for the codeplug; it must not exist`; `--allow-untested-model` says `Read a model that is not tested with hydra yet (this run only; a radio whose series is not known is refused)`; `--keep-packed` says `Keep the packed stream and its sidecar in the backup folder of hydra`

#### Scenario: Program help
- **WHEN** the help of the program is shown
- **THEN** it lists the four commands and says that Ctrl-C waits

### Requirement: H13.24 Messages of errors
An error of `radio-info` or `radio-read` that this requirement names SHALL give a user message that says what happened and what to do next, and the earlier text as detail (H13.4, H13.20). The code and the exit code SHALL stay. No message, detail or hint SHALL hold a serial number, a payload byte or content of an image.

Tests: see the scenarios

#### Scenario: Device
- **WHEN** no device is found, another program holds the USB interface, or the operating system denies access
- **THEN** the messages are `No supported Hytera radio found. Switch the radio on and connect it by USB.` (the JSON code stays `io`, as the kit gives it), `The radio is in use by another program. Close the other program and try again.` and `hydra has no permission to use the USB device of the radio. Give your user access to the device (on Linux with a device permission rule) and try again. Run `hydra udev-rule` for the rule that gives your user access.`

Tests of this scenario: `the_errors_of_a_user_have_a_message_and_a_detail`, `a_radio_that_does_not_answer_gives_the_message_and_keeps_the_code`, `the_errors_of_a_user_have_messages_for_radio_read`, `a_radio_whose_series_is_not_known_gets_the_series_message`, `an_existing_out_and_a_usage_error_open_no_device`, `an_untested_model_without_the_flag_is_refused_with_the_kit_style_error`, `ctrl_c_ends_the_run_without_a_file`, `a_planted_serial_number_and_key_are_in_no_output_of_the_command`

#### Scenario: No answer
- **WHEN** the radio does not answer: a transport timeout, or a session failure with the reason timeout, also inside a leave result
- **THEN** the message is `The radio did not answer. Check that the radio is switched on and that the USB cable is connected, then try again.`

#### Scenario: Ctrl-C
- **WHEN** `radio-read` is stopped by Ctrl-C
- **THEN** the message is `The read was stopped. No file was saved.` and then `The radio can be used normally.` when the mode was not entered or the leave frame was answered, or `Switch the radio off and on before you use it again.` otherwise

#### Scenario: Refusals
- **WHEN** a model is not tested, a series is not known, or OUT exists
- **THEN** the messages are `The model <model text> is not tested with hydra yet. To read it anyway, repeat the command with --allow-untested-model.` (code model-untested, exit 4), `hydra cannot read this radio: its series is not known. hydra reads only radios of the series HP7/HM7. Nothing was read.` with the detail `the series of the model text <model text> is not known` (code family-not-first, exit 4), and `The file <OUT> exists already. hydra never overwrites a file. Give the name of a new file.` (code out-exists, exit 1, no device opened)
