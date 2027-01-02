## MODIFIED Requirements

### Requirement: H13.19 Command radio-read
The program SHALL add `radio-read` as a kit extension with an optional OUT, `--allow-untested-model`, `--keep-packed` and `--json`, not offered over MCP. A usage error SHALL exit with 2, with no open. The system radio IO SHALL have a packet opener.

Tests: `the_help_lists_the_four_commands_and_says_that_ctrl_c_waits`, `radio_read_is_not_offered_over_mcp`, `an_existing_out_and_a_usage_error_open_no_device`, `the_io_has_a_packet_opener`, `the_manifest_has_usb`

#### Scenario: Usage error
- **WHEN** `radio-read` gets an extra argument or an unknown option
- **THEN** the exit code is 2 and the fake opener records no open call

#### Scenario: No OUT
- **WHEN** `radio-read` gets no OUT
- **THEN** it is not a usage error, and the image goes to the default name of H6.15

Tests of this scenario: `radio_read_with_no_out_is_not_a_usage_error`, `a_read_with_no_out_saves_to_the_default_name_in_the_current_folder`

#### Scenario: System transport
- **WHEN** the system radio IO is made and the manifest is read
- **THEN** the IO has a packet opener, and `[dependencies]` holds the feature `usb`

#### Scenario: No MCP tool
- **WHEN** the tool tier of `radio-read` is asked
- **THEN** it is not offered

### Requirement: H13.23 Help texts
The help texts of `radio-info`, `radio-read` and `udev-rule` SHALL use the words of H13.21. They SHALL NOT name families or frames, and only the help of `--keep-packed` SHALL name the packed stream. The help of `show` stays.

Tests: `the_help_of_radio_read_uses_the_user_words`, `the_help_and_the_output_use_the_user_words`, `the_help_lists_the_four_commands_and_says_that_ctrl_c_waits`, `the_help_uses_the_user_words_and_the_command_is_not_offered_over_mcp`

#### Scenario: Texts
- **WHEN** the help of each command is shown
- **THEN** `radio-info` says `Show the connected radio: name, model text, series, firmware and status (read-only)`
- **AND** `radio-read` says `Read the codeplug of the connected radio and save it to OUT or to a default file name (read-only; Ctrl-C waits for the radio and then stops the read)`; OUT says `The new file for the codeplug; it must not exist. Without OUT: <MODEL>.img in the current folder`; `--allow-untested-model` says `Read a model that is not tested with hydra yet (this run only; a radio whose series is not known is refused)`; `--keep-packed` says `Keep the packed stream and its sidecar in the backup folder of hydra`

#### Scenario: Program help
- **WHEN** the help of the program is shown
- **THEN** it lists the four commands and says that Ctrl-C waits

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
- **WHEN** a model is not tested, a series is not known, OUT exists, or all default names are taken
- **THEN** the messages are `The model <model text> is not tested with hydra yet. To read it anyway, repeat the command with --allow-untested-model.` (code model-untested, exit 4), `hydra cannot read this radio: its series is not known. hydra reads only radios of the series HP7/HM7. Nothing was read.` with the detail `the series of the model text <model text> is not known` (code family-not-first, exit 4), and `The file <OUT> exists already. hydra never overwrites a file. Give the name of a new file.` (code out-exists, exit 1, no device opened), and `The file names <MODEL>.img to <MODEL>_99.img exist already. hydra never overwrites a file. Give the name of a new file.` (code out-exists, exit 1, before the read starts; the series and status refusals come first)

### Requirement: H13.25 README
The README SHALL show the new output of `radio-info` and `radio-read` and one error with a detail line, and SHALL NOT use the phrases of H13.22 for user output. It SHALL name the two verified models with the system of each test: the HP785 on macOS and the HM785 on Linux. After Ctrl-C in `radio-read`, it SHALL tell the user to follow the message of the program. The advice to disconnect the radio or switch it off and on after a failed run or Ctrl-C SHALL be for `radio-info`.

Tests: no test

#### Scenario: Examples
- **WHEN** the README is read
- **THEN** it shows the lines radio, model text, series, status, size and saved to, and one error with a detail line
- **AND** it shows `radio-read` without OUT, with one sentence on the default name: the model, the counter, and that no file is overwritten

#### Scenario: Models and Ctrl-C
- **WHEN** the README is read
- **THEN** it names both verified models with macOS for the first and Linux for the second, and it gives the advice after Ctrl-C by command
