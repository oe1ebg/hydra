## ADDED Requirements

### Requirement: H13.21 User words
One product module SHALL map the pack's internal names to user names, and no other product file SHALL hold these user names. The pack, its dictionary and its specs keep their internal names.

Tests: `the_names_map_to_the_user_words`, `the_size_is_in_tenths_of_a_megabyte`, `the_radio_name_follows_the_series`

#### Scenario: Series and layouts
- **WHEN** the first family, a family that is not known and each layout are mapped
- **THEN** the series is `HP7/HM7` or `not known` (null in JSON), and the layouts are `HP7/HM7`, `older series`, `older series, variant A`, `older series, variant B` and `not known`

#### Scenario: Status and radio name
- **WHEN** a status and a model text are mapped
- **THEN** verified is `tested with hydra`, and unverified and unknown are `not tested with hydra yet`; the JSON values stay verified, unverified and unknown
- **AND** the radio name is `Hytera ` and the model text up to the first `-` when the series is known, and the model text otherwise

#### Scenario: Size
- **WHEN** the sizes 4584421, 49999, 50000 and 0 are formatted
- **THEN** the texts are `4.6 MB (4584421 bytes)`, `0.0 MB (49999 bytes)`, `0.1 MB (50000 bytes)` and `0.0 MB (0 bytes)`, with tenths = (n + 50000) / 100000 in integer arithmetic

### Requirement: H13.22 No internal names in the output
No result text, error text, help text or JSON value of `radio-info`, `radio-read` and `show`, except the member code of an error object, SHALL hold the phrases `first family`, `older family`, `first_family`, `older_family` or `older_variant`, or a line value or JSON string equal to `first`. The error codes SHALL stay as they are, also `family-not-first`.

Tests: see the scenarios

#### Scenario: Banned phrases
- **WHEN** each command runs in text and JSON mode over the synthetic cases and its help is shown
- **THEN** no output holds a banned phrase, and the error codes are unchanged

Tests of this scenario: `the_help_and_the_output_use_the_user_words`, `the_help_of_radio_read_uses_the_user_words`, `the_layouts_and_the_findings_have_the_user_names`, `a_radio_whose_series_is_not_known_gets_the_series_message`

### Requirement: H13.23 Help texts
The help texts of `radio-info` and `radio-read` SHALL use the words of H13.21. They SHALL NOT name families or frames, and only the help of `--keep-packed` SHALL name the packed stream. The help of `show` stays.

Tests: `the_help_of_radio_read_uses_the_user_words`, `the_help_and_the_output_use_the_user_words`, `the_help_lists_the_three_commands_and_says_that_ctrl_c_waits`

#### Scenario: Texts
- **WHEN** the help of each command is shown
- **THEN** `radio-info` says `Show the connected radio: name, model text, series, firmware and status (read-only)`
- **AND** `radio-read` says `Read the codeplug of the connected radio and save it to OUT (read-only; Ctrl-C waits for the radio and then stops the read)`; OUT says `The new file for the codeplug; it must not exist`; `--allow-untested-model` says `Read a model that is not tested with hydra yet (this run only; a radio whose series is not known is refused)`; `--keep-packed` says `Keep the packed stream and its sidecar in the backup folder of hydra`

#### Scenario: Program help
- **WHEN** the help of the program is shown
- **THEN** it lists the three commands and says that Ctrl-C waits

### Requirement: H13.24 Messages of errors
An error of `radio-info` or `radio-read` that this requirement names SHALL give a user message that says what happened and what to do next, and the earlier text as detail (H13.4, H13.20). The code and the exit code SHALL stay. No message, detail or hint SHALL hold a serial number, a payload byte or content of an image.

Tests: see the scenarios

#### Scenario: Device
- **WHEN** no device is found, another program holds the USB interface, or the operating system denies access
- **THEN** the messages are `No supported Hytera radio found. Switch the radio on and connect it by USB.` (the JSON code stays `io`, as the kit gives it), `The radio is in use by another program. Close the other program and try again.` and `hydra has no permission to use the USB device of the radio. Give your user access to the device (on Linux with a device permission rule) and try again.`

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

### Requirement: H13.25 README
The README SHALL show the new output of `radio-info` and `radio-read` and one error with a detail line, and SHALL NOT use the phrases of H13.22 for user output.

Tests: no test

#### Scenario: Examples
- **WHEN** the README is read
- **THEN** it shows the lines radio, model text, series, status, size and saved to, and one error with a detail line

## MODIFIED Requirements

### Requirement: H13.4 Output
The text output of `radio-info` SHALL be exactly five lines: radio, model text, series, firmware and status, with the names and texts of H13.21. With `--json` the output SHALL be one object with exactly the members radio, model, series, firmware and status. The result SHALL go to stdout and an error to stderr. An error that H13.24 names SHALL have a user message and a detail. It applies to `radio-info` only.

Tests: see the scenarios

#### Scenario: Text and JSON
- **WHEN** a synthetic identity is shown in both modes
- **THEN** the text has exactly the five lines `radio: <radio name>`, `model text: <model text>`, `series: <series>`, `firmware: <firmware or not known>` and `status: <status text>`
- **AND** the JSON parses as one object with exactly the five members; series is the series name or null, firmware is null when not known, status is verified, unverified or unknown, and family and model_status are absent

Tests of this scenario: `radio_info_shows_the_identity_as_five_lines`, `the_json_output_is_one_object_with_five_members`, `the_errors_of_a_user_have_a_message_and_a_detail`, `an_error_without_a_user_message_keeps_its_output`

#### Scenario: Error
- **WHEN** the run fails with an error that H13.24 names
- **THEN** text mode writes `error: <user message>`, `detail: <technical text>` and the hint lines to stderr, and nothing to stdout
- **AND** `--json` writes the kit's error object to stdout with the user message in message and the technical text in the new member detail; the code and the exit code do not change

#### Scenario: Other error
- **WHEN** the run fails with another error
- **THEN** its output is the kit's, as before

### Requirement: H13.9 One document
The text and the JSON of `show` SHALL both come from the one document of the pack's render function, with `hide_unknown_content` on and `reveal_hidden` off, plus the file facts. The document SHALL have the user names of H13.21 in the value of layout and in each layout finding, and no other change. `show` SHALL NOT print from the raw image, and the product SHALL hold no list of nodes, offsets or hidden ranges.

Tests: `the_product_holds_no_node_number_offset_or_range_list`

#### Scenario: Same document
- **WHEN** one synthetic image is shown as a bare image, in a plain container and in a protected container
- **THEN** the member codeplug of the JSON is the same, and it equals the render output for the same audience, apart from the user names of the layouts

Tests of this scenario: `a_bare_image_and_both_containers_give_the_same_codeplug`, `the_json_has_the_two_members_and_the_codeplug_is_the_render_document`

### Requirement: H13.13 Text
The text SHALL show the file facts, the layout (with its user name of H13.21), the findings, each table with the position and the decoded fields of its entries, and one line for each node with its counts. Marks, unresolved references and the status unconfirmed SHALL be visible, also in the table fields. The text SHALL print no hex run. When the document has no tables, the text SHALL give one line with the reason.

Tests: `every_table_field_mark_and_reference_of_the_table_images_is_in_the_text`

#### Scenario: Added table
- **WHEN** the formatter gets a document with one more table and one more field
- **THEN** the text holds both, because the formatter walks the document

Tests of this scenario: `the_formatter_shows_a_table_and_a_field_that_it_does_not_know`

#### Scenario: No tables
- **WHEN** an older-family image, an image with an unknown layout, or a first-family image with `--shared` is shown
- **THEN** the text has the line `tables: none (the layout has no tables)`, `tables: none (the layout is not known)` or `tables: left out of shared output`, and the exit code is 0
- **AND** the line "left out of shared output" appears only for a layout that has tables and only in shared output; the product gets the answer whether a layout has tables from the pack and holds no list of layouts, also when the document shows the user name of the layout

Tests of this scenario: `a_layout_without_tables_gives_a_line_that_says_so_and_exit_0`

#### Scenario: Hex
- **WHEN** a name has bytes after its end
- **THEN** the text holds the mark `bytes_after_terminator` and a form such as `[hex, 8 bytes]`, and the bytes show in no form; the JSON keeps them as the pack gives them

Tests of this scenario: `the_bytes_after_the_end_of_a_name_show_as_a_mark_and_a_length_in_the_text_and_never_as_hex`

#### Scenario: Findings and status
- **WHEN** an image with a finding, and an image with unconfirmed table fields, are shown
- **THEN** the text holds the line `findings:` with the kind of each finding of the codeplug, and the word unconfirmed for each table field with that status

Tests of this scenario: `the_findings_of_the_codeplug_are_in_the_text`, `the_status_unconfirmed_is_in_the_table_fields_of_the_text`

#### Scenario: Node lines
- **WHEN** an image is shown
- **THEN** each node line has counts that equal the sums in the document

Tests of this scenario: `each_node_line_has_the_counts_that_the_document_sums_to`

#### Scenario: Counts
- **WHEN** a node line is shown
- **THEN** each byte of the node counts once as decoded, unknown or hidden, also when several fields share it, and a byte with at least one unknown bit counts as unknown
- **AND** the three counts add up to the data length of the node, and the text holds no hex run and no unknown bit content

Tests of this scenario: `each_node_line_has_the_counts_that_the_document_sums_to`, `the_new_fields_are_in_the_text_and_the_unknown_bits_are_not`

### Requirement: H13.15 JSON
With `--json`, `show` SHALL write one JSON object with exactly the two members `file` (the file facts) and `codeplug` (the render document with the user names of H13.21 in the value of layout and in each layout finding, where the member series replaces the member family, and no other change).

Tests: `the_json_has_the_two_members_and_the_codeplug_is_the_render_document`, `the_layouts_and_the_findings_have_the_user_names`

#### Scenario: Members
- **WHEN** `show --json` runs
- **THEN** stdout parses as one object with exactly the members file and codeplug

### Requirement: H13.20 Output and exit codes of radio-read
Progress SHALL go to stderr and a good read SHALL exit with 0. A driver error SHALL exit with the kit's code. A refusal for the series or the status SHALL exit with 4, and an image that is not good with 1. Text-mode errors SHALL leave stdout empty. An error that H13.24 names SHALL have the form of H13.4.

Tests: see the scenarios

#### Scenario: Driver error
- **WHEN** the radio fails at the enter step
- **THEN** the exit code is the kit's, nothing goes to stdout in text mode, and the error on stderr names the step and the password hint

Tests of this scenario: `a_failed_run_saves_nothing_and_exits_with_the_kits_code`, `an_untested_model_without_the_flag_is_refused_with_the_kit_style_error`, `a_radio_whose_series_is_not_known_gets_the_series_message`, `the_errors_of_a_user_have_messages_for_radio_read`

#### Scenario: Form of an error
- **WHEN** an error that H13.24 names happens
- **THEN** the output has the user message, then the detail with the technical text of the command before this change, then the hint lines; the codes and the exit codes do not change
