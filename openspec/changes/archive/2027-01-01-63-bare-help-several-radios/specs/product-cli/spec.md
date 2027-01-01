## ADDED Requirements

### Requirement: H13.31 Help on a bare call
A call with no argument after the program name SHALL print the text of `hydra --help` on stdout and nothing on stderr, open no device and exit with 0. A function of the product library SHALL do it; every other call stays with the kit's `main`. This bridge goes when the kit offers it.

Tests: `a_bare_call_prints_the_help_and_opens_no_device`, `an_unknown_command_and_a_call_with_only_an_option_stay_usage_errors`

#### Scenario: Bare call
- **WHEN** `hydra` runs with no argument
- **THEN** stdout equals the stdout of `hydra --help`, stderr is empty, no device is opened and the exit code is 0

#### Scenario: Other calls
- **WHEN** `hydra no-such-command` or `hydra --json` runs
- **THEN** the kit's usage error is given and the exit code is 2

## MODIFIED Requirements

### Requirement: H13.2 Command
The program SHALL add the read-only subcommand `radio-info` as a kit extension. It SHALL take only the kit's global `--json`, SHALL call the pack's identify function with the product's opener (the kit's USB opener with the pack's USB declaration) and SHALL NOT be offered over MCP. The built-in identify cannot show the family or the status.

Tests: `radio_info_takes_no_argument_and_a_usage_error_is_exit_2`, `radio_info_is_not_offered_over_mcp`, `radio_info_shows_the_identity_as_four_lines`

#### Scenario: Usage error
- **WHEN** `radio-info` gets an extra argument or option
- **THEN** the exit code is 2 and no frame is sent

#### Scenario: No MCP tool
- **WHEN** the tool list of the `mcp` subcommand is read
- **THEN** it does not contain radio-info

### Requirement: H13.24 Messages of errors
An error of `radio-info` or `radio-read` that this requirement names SHALL give a user message that says what happened and what to do next, and the earlier text as detail (H13.4, H13.20). The code and the exit code SHALL stay. No message, detail or hint SHALL hold a serial number, a payload byte or content of an image.

Tests: see the scenarios

#### Scenario: Device
- **WHEN** no device is found, several supported devices are connected, another program holds the USB interface, or the operating system denies access
- **THEN** the messages are `No supported Hytera radio found. Switch the radio on and connect it by USB.` (the JSON code stays `io`, as the kit gives it), `Several supported Hytera radios are connected. Connect only one radio and try again. Nothing was read.` (the kit's text `device-ambiguous` is the detail, the JSON code and the exit code stay as the kit gives them, no serial number, port name or USB id is in the message, and with this error `radio-read` opens no device, sends no frame and makes no OUT file), `The radio is in use by another program. Close the other program and try again.` and `hydra has no permission to use the USB device of the radio. Give your user access to the device (on Linux with a device permission rule) and try again. Run `hydra udev-rule` for the rule that gives your user access.`

Tests of this scenario: `the_errors_of_a_user_have_a_message_and_a_detail`, `a_radio_that_does_not_answer_gives_the_message_and_keeps_the_code`, `the_errors_of_a_user_have_messages_for_radio_read`, `several_radios_have_a_message_without_a_number`, `several_radios_give_the_message_and_keep_the_kits_text_code_and_exit`, `several_radios_give_the_message_and_open_and_write_nothing`, `a_radio_whose_series_is_not_known_gets_the_series_message`, `an_existing_out_and_a_usage_error_open_no_device`, `an_untested_model_without_the_flag_is_refused_with_the_kit_style_error`, `ctrl_c_ends_the_run_without_a_file`, `a_planted_serial_number_and_key_are_in_no_output_of_the_command`

#### Scenario: No answer
- **WHEN** the radio does not answer: a transport timeout, or a session failure with the reason timeout, also inside a leave result
- **THEN** the message is `The radio did not answer. Check that the radio is switched on and that the USB cable is connected, then try again.`

#### Scenario: Ctrl-C
- **WHEN** `radio-read` is stopped by Ctrl-C
- **THEN** the message is `The read was stopped. No file was saved.` and then `The radio can be used normally.` when the mode was not entered or the leave frame was answered, or `Switch the radio off and on before you use it again.` otherwise

#### Scenario: Refusals
- **WHEN** a model is not tested, a series is not known, or OUT exists
- **THEN** the messages are `The model <model text> is not tested with hydra yet. To read it anyway, repeat the command with --allow-untested-model.` (code model-untested, exit 4), `hydra cannot read this radio: its series is not known. hydra reads only radios of the series HP7/HM7. Nothing was read.` with the detail `the series of the model text <model text> is not known` (code family-not-first, exit 4), and `The file <OUT> exists already. hydra never overwrites a file. Give the name of a new file.` (code out-exists, exit 1, no device opened)
