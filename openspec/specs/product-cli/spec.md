# product-cli Specification

## Purpose

The program `hydra`, built from the kit's command line layer. It has four commands: `radio-info`, that shows
the identity of the connected radio, `radio-read`, that reads the codeplug of the connected radio and saves the bare image,
`show`, that shows the decoded codeplug of a vendor file or a saved image, and `udev-rule`, that prints the Linux rule
for the USB access of the user.
The product has no radio of its own in the kit's sense and an empty kit, so no built-in radio command reaches a device
and no built-in file command decodes an image. No gap stays open in `capture export`: it quotes no content of a file
that is not a capture (H13.3). Private identity values never reach the output, and `show` never shows a hidden value (capabilities
`radio-identity` and `secret-data`).

## Requirements

### Requirement: H13.1 Program
A new workspace member SHALL build the binary `hydra` with the kit's command line layer at the pinned kit commit. `hydra --help` and `hydra --version` SHALL work without a radio, open no device and exit with 0. The help SHALL list `radio-info`, `show`, `radio-read` and `udev-rule`. No other dependency SHALL be added.

Tests: `help_and_version_work_without_a_radio`, `the_help_lists_the_four_commands_and_says_that_ctrl_c_waits`

#### Scenario: Help and version
- **WHEN** `hydra --help` and `hydra --version` run
- **THEN** the help lists radio-info, show, radio-read and udev-rule, the version prints the name and the version, and both exit with 0

### Requirement: H13.2 Command
The program SHALL add the read-only subcommand `radio-info` as a kit extension. It SHALL take only the kit's global `--json`, SHALL call the pack's identify function with the product's opener (the kit's USB opener with the pack's USB declaration) and SHALL NOT be offered over MCP. The built-in identify cannot show the family or the status.

Tests: `radio_info_takes_no_argument_and_a_usage_error_is_exit_2`, `radio_info_is_not_offered_over_mcp`, `radio_info_shows_the_identity_as_four_lines`

#### Scenario: Usage error
- **WHEN** `radio-info` gets an extra argument or option
- **THEN** the exit code is 2 and no frame is sent

#### Scenario: No MCP tool
- **WHEN** the tool list of the `mcp` subcommand is read
- **THEN** it does not contain radio-info

### Requirement: H13.3 No built-in radio access
The product's radio list SHALL be empty, so every built-in radio command (identify, read, write, restore and the rest) SHALL refuse before it opens a device. The product's kit SHALL hold no file format, so no built-in file command decodes an image. The built-in `capture export`, and its MCP tool, SHALL NOT quote a file that is not a capture.

Tests: `the_built_in_radio_commands_refuse_before_they_open_a_device`, `the_kit_holds_no_pack_so_no_file_command_decodes_an_image`

#### Scenario: Built-in commands
- **WHEN** the built-in identify, read, write or restore runs
- **THEN** it gives a refusal and the fake opener records no open call

#### Scenario: Not a capture
- **WHEN** the built-in `capture export`, or its MCP tool, gets a file that is not a capture, for example an image, with a planted pattern in it
- **THEN** the command exits with a non-zero code, in text mode and with `--json`, and the MCP call gives an error
- **AND** the pattern is in no stdout, no stderr, no MCP answer and no file that the command writes, and no device is opened

Tests of this scenario: `a_file_that_is_not_a_capture_is_in_no_output_of_capture_export`, `a_file_that_is_not_a_capture_is_in_no_answer_of_the_mcp_tool`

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

### Requirement: H13.5 Exit codes
`radio-info` SHALL exit with 0 for an identity, also when the family is not known or the status is not verified. A usage error SHALL give 2. A driver error SHALL give the code that the kit's exit table returns for it. This requirement applies to `radio-info` only; H13.17 gives the exit codes of `show`.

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

### Requirement: H13.7 Command show
The program SHALL have the read-only subcommand `show` as a kit extension. It SHALL take exactly one path FILE, the flag `--shared` and the kit's global `--json`. It SHALL NOT be offered over MCP. The kit of the product SHALL stay without a pack and its radio list SHALL stay empty.

Tests: `the_help_lists_show_and_the_command_takes_one_file_and_the_flag_shared`, `a_usage_error_is_exit_2_and_has_no_result`, `show_is_not_offered_over_mcp_and_the_kit_stays_empty`

#### Scenario: Usage error
- **WHEN** `show` gets no path, two paths or an unknown option
- **THEN** the exit code is 2 and nothing is written to stdout

### Requirement: H13.8 File checks
`show` SHALL open only a regular file, or a symbolic link to one, of at most 64 MiB (unconfirmed limit). It SHALL check the file type before the open, open it read-only with a flag that does not wait, and check the opened file again. It SHALL read at most the limit plus one byte, let the content decide the kind, and SHALL NOT panic on a damaged file.

Tests: `only_a_regular_file_is_opened_and_the_content_decides_the_kind`

#### Scenario: Not a regular file
- **WHEN** the path is a folder, a named pipe or a missing file
- **THEN** the run is refused with exit code 1, and the pipe case returns without blocking

Tests of this scenario: `a_symbolic_link_works_and_a_named_pipe_is_refused_without_blocking`

#### Scenario: Pipe in place of the file
- **WHEN** a named pipe takes the place of the file between the check and the open, and the open step runs on it with no writer
- **THEN** it returns `not_a_regular_file` and does not block
- **AND** the open does not wait on the Unix targets where the product declares the flag value (Linux, Android, macOS, iOS and the BSDs); on other targets the two checks stay and the open can wait
- **AND** no dependency is added for the flag

Tests of this scenario: `the_open_step_refuses_a_pipe_without_waiting_for_a_writer`, `the_product_adds_no_dependency_for_the_open`

#### Scenario: Too large
- **WHEN** the file has 64 MiB plus one byte
- **THEN** the run is refused with the code `file_too_large`

Tests of this scenario: `a_file_over_the_limit_is_refused_and_one_at_the_limit_is_read`

#### Scenario: Damaged files
- **WHEN** a bare image and both container kinds are cut at many lengths or have single bytes flipped
- **THEN** each run gives exit code 0 or 1 and no panic, and no hidden pattern shows

Tests of this scenario: `cut_files_and_files_with_a_flipped_byte_give_a_result_or_a_refusal_and_never_a_planted_pattern`

### Requirement: H13.9 One document
The text and the JSON of `show` SHALL both come from the one document of the pack's render function, with `hide_unknown_content` on and `reveal_hidden` off, plus the file facts. The document SHALL have the user names of H13.21 in the value of layout and in each layout finding, and no other change. `show` SHALL NOT print from the raw image, and the product SHALL hold no list of nodes, offsets or hidden ranges.

Tests: `the_product_holds_no_node_number_offset_or_range_list`

#### Scenario: Same document
- **WHEN** one synthetic image is shown as a bare image, in a plain container and in a protected container
- **THEN** the member codeplug of the JSON is the same, and it equals the render output for the same audience, apart from the user names of the layouts

Tests of this scenario: `a_bare_image_and_both_containers_give_the_same_codeplug`, `the_json_has_the_two_members_and_the_codeplug_is_the_render_document`

### Requirement: H13.10 File facts
Both output forms SHALL show the file facts: the kind, the sizes, the container version, the findings of H7.7, and the model code, model string and firmware version of H7.9, each marked unconfirmed. Each of these three SHALL show its text only up to the first zero byte, and the bytes after it by count only. The sections and the extra bytes SHALL show their length only. The display name SHALL NOT be shown.

Tests: `the_file_facts_are_in_both_forms_and_show_no_display_name_or_opaque_bytes`

#### Scenario: Planted bytes
- **WHEN** a file has a display name, section bytes and extra bytes with known patterns
- **THEN** no pattern shows in stdout or stderr in any encoding, and the text shows the same facts as the JSON member file

Tests of this scenario: `the_container_sections_and_the_extra_bytes_show_their_length_only`

#### Scenario: Bytes after a header text
- **WHEN** a header value has text, zero bytes and more bytes after them
- **THEN** only the text before the first zero byte shows, in text and JSON, for both audiences, and the JSON value has exactly the members `text`, `rest_length` and `status`
- **AND** when that text is not ASCII, or the image is too short for the value, the text is none and no byte of the value shows; the file module of the pack (H7.9) does not change

Tests of this scenario: `a_header_text_shows_up_to_the_first_zero_byte_and_the_rest_by_count_only`

### Requirement: H13.11 Audience
The default audience of `show` SHALL be local. The flag `--shared` SHALL select the shared audience, and the text SHALL then state that names, numbers and contacts are left out. The rules of H11.5 SHALL also apply to the text and the file facts.

Tests: `local_is_the_default_and_shared_leaves_names_numbers_and_contacts_out`

#### Scenario: Shared
- **WHEN** `show --shared` runs on two images that differ only in the content of their records
- **THEN** stdout and stderr are equal, and they hold no name, number or contact

### Requirement: H13.12 Hidden values stay hidden
Every range that H11 and H10.10 hide SHALL show the kit's marker in the output of `show`. `show` SHALL have no option that reveals hidden values and SHALL NOT set `reveal_hidden`. The unknown bytes SHALL show place and length only (H11.6).

Tests: `a_hidden_range_and_unknown_bytes_never_show_content_in_any_form`, `a_usage_error_is_exit_2_and_has_no_result`

#### Scenario: Planted patterns
- **WHEN** patterns sit in each hidden range and in the unknown bytes of the synthetic images
- **THEN** they show in no output, as text, hex or base64, in text and JSON, with and without `--shared`, and an option such as `--reveal` gives exit code 2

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

### Requirement: H13.14 Escape
Each text value from the file SHALL be quoted in the text, and each character that does not print SHALL be escaped, also direction marks and zero-width characters, as the debug escape of the standard library does.

Tests: `text_from_the_file_is_quoted_and_every_character_that_does_not_print_is_escaped`

#### Scenario: Escaped
- **WHEN** a name holds a direction mark, a zero-width character and a quote, and the model string holds a control character
- **THEN** none of these shows raw in the text

### Requirement: H13.15 JSON
With `--json`, `show` SHALL write one JSON object with exactly the two members `file` (the file facts) and `codeplug` (the render document with the user names of H13.21 in the value of layout and in each layout finding, where the member series replaces the member family, and no other change).

Tests: `the_json_has_the_two_members_and_the_codeplug_is_the_render_document`, `the_layouts_and_the_findings_have_the_user_names`

#### Scenario: Members
- **WHEN** `show --json` runs
- **THEN** stdout parses as one object with exactly the members file and codeplug

### Requirement: H13.16 Streams and errors
The result of `show` SHALL go to stdout and an error to stderr. A local run SHALL write one line on stderr that says the output is private, holds names and contacts, and that `--shared` makes output for another person; a shared run writes none. No error SHALL hold content of the file. In text mode, the path in the error line SHALL be escaped by the rule of H13.14.

Tests: `the_notice_is_one_line_on_stderr_for_a_local_run_and_none_for_shared`

#### Scenario: Refusal
- **WHEN** a damaged file is shown with `--json`
- **THEN** stdout holds one object with exactly `code` and `message`, and neither member holds the path or file bytes
- **AND** the code is the pack's stable reason, or one of `file_not_read`, `not_a_regular_file` and `file_too_large`, and in text mode the path is in the stderr line only, quoted, with each character that does not print escaped (a path that is not valid UTF-8 is converted with replacement characters first)

Tests of this scenario: `a_refusal_gives_the_packs_reason_or_a_code_of_the_product_and_no_content`, `the_error_line_escapes_the_path_and_the_json_leaves_it_out`

### Requirement: H13.17 Exit codes of show
`show` SHALL exit with 0 for a result, also with findings, an unknown layout or no table. It SHALL exit with 1 for a file that is not read or is refused, with no partial result, and with 2 for a usage error. A failed write to stdout SHALL give 1. A closed pipe on stdout SHALL end the command quietly with 0.

Tests: `images_with_findings_an_unknown_layout_or_no_table_exit_0_and_a_failed_write_gives_1_but_a_closed_pipe_0`, `a_refusal_gives_the_packs_reason_or_a_code_of_the_product_and_no_content`

#### Scenario: Writer
- **WHEN** the output writer fails with a broken pipe, or with another error
- **THEN** the exit codes are 0 with no error text, and 1

### Requirement: H13.18 Read-only
`show` SHALL open FILE for reading only. It SHALL create no file, open no device and send no frame (S1, S2, S3). The file I/O SHALL be in the product, and the pack SHALL keep working on byte buffers only (H7.11, H11.7).

Tests: `the_input_and_its_folder_do_not_change`, `the_new_modules_do_no_io`

#### Scenario: No change
- **WHEN** `show` has run on a file
- **THEN** the file has the same bytes and its folder has no new entry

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
- **THEN** the check fails for a plan in which an archive does not list the file as an asset, and passes when all three archives list it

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
- **THEN** the steps are in this order: print the rule with `hydra udev-rule` or copy the file from the archive, put it into `/etc/udev/rules.d/` with the same file name, run `sudo udevadm control --reload-rules`, run `sudo udevadm trigger` or connect the radio again, and check with `hydra radio-info`
- **AND** it says that the user must keep the file name, that the rule gives access to the user at the seat with no group and no root for hydra, and that it is tested on Linux (Debian 13, x86_64) with one HM785, product id 0x0A11, and not tested with product id 0x0A12 (source kind: radio)

### Requirement: H13.31 Help on a bare call
A call with no argument after the program name SHALL print the text of `hydra --help` on stdout and nothing on stderr, open no device and exit with 0. A function of the product library SHALL do it; every other call stays with the kit's `main`. This bridge goes when the kit offers it.

Tests: `a_bare_call_prints_the_help_and_opens_no_device`, `an_unknown_command_and_a_call_with_only_an_option_stay_usage_errors`

#### Scenario: Bare call
- **WHEN** `hydra` runs with no argument
- **THEN** stdout equals the stdout of `hydra --help`, stderr is empty, no device is opened and the exit code is 0

#### Scenario: Other calls
- **WHEN** `hydra no-such-command` or `hydra --json` runs
- **THEN** the kit's usage error is given and the exit code is 2
