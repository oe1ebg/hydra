# product-cli Specification

## Purpose

The program `hydra`, built from the kit's command line layer. It has three commands: `radio-info`, that shows
the identity of the connected radio, `radio-read`, that reads the codeplug of the connected radio and saves the bare image,
and `show`, that shows the decoded codeplug of a vendor file or a saved image.
The product has no radio of its own in the kit's sense and an empty kit, so no built-in radio command reaches a device
and no built-in file command decodes an image. One kit gap stays open: an error of `capture export` can show a part of
an image (H13.3). Private identity values never reach the output, and `show` never shows a hidden value (capabilities
`radio-identity` and `secret-data`).

## Requirements

### Requirement: H13.1 Program
A new workspace member SHALL build the binary `hydra` with the kit's command line layer at the pinned kit commit. `hydra --help` and `hydra --version` SHALL work without a radio, open no device and exit with 0. The help SHALL list `radio-info`, `show` and `radio-read`. No other dependency SHALL be added.

Tests: `help_and_version_work_without_a_radio`, `the_help_lists_the_three_commands_and_says_that_ctrl_c_waits`

#### Scenario: Help and version
- **WHEN** `hydra --help` and `hydra --version` run
- **THEN** the help lists radio-info, show and radio-read, the version prints the name and the version, and both exit with 0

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
The text output of `radio-info` SHALL have one line each for model, firmware, family and model status. With `--json` the output SHALL be one object with exactly these four members, and firmware null if not known. The result SHALL go to stdout and an error to stderr, but with `--json` an error SHALL be the kit's error object on stdout. It applies to `radio-info` only.

Tests: `radio_info_shows_the_identity_as_four_lines`, `the_json_output_is_one_object_with_four_members`

#### Scenario: Text and JSON
- **WHEN** a synthetic identity is shown in both modes
- **THEN** the text has exactly four lines, and the JSON parses as one object with exactly four members

#### Scenario: Error
- **WHEN** the run fails
- **THEN** the text mode writes nothing to stdout, and `--json` writes the kit's error object to stdout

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
The text and the JSON of `show` SHALL both come from the one document of the pack's render function, with `hide_unknown_content` on and `reveal_hidden` off, plus the file facts. `show` SHALL NOT print from the raw image, and the product SHALL hold no list of nodes, offsets or hidden ranges.

Tests: `the_product_holds_no_node_number_offset_or_range_list`

#### Scenario: Same document
- **WHEN** one synthetic image is shown as a bare image, in a plain container and in a protected container
- **THEN** the member codeplug of the JSON is the same, and it equals the render output for the same audience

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
The text SHALL show the file facts, the layout, the findings, each table with the position and the decoded fields of its entries, and one line for each node with its counts. Marks, unresolved references and the status unconfirmed SHALL be visible, also in the table fields. The text SHALL print no hex run. When the document has no tables, the text SHALL give one line with the reason.

Tests: `every_table_field_mark_and_reference_of_the_table_images_is_in_the_text`

#### Scenario: Added table
- **WHEN** the formatter gets a document with one more table and one more field
- **THEN** the text holds both, because the formatter walks the document

Tests of this scenario: `the_formatter_shows_a_table_and_a_field_that_it_does_not_know`

#### Scenario: No tables
- **WHEN** an older-family image, an image with an unknown layout, or a first-family image with `--shared` is shown
- **THEN** the text has the line `tables: none (the layout has no tables)`, `tables: none (the layout is not known)` or `tables: left out of shared output`, and the exit code is 0
- **AND** the line "left out of shared output" appears only for a layout that has tables and only in shared output; the product gets the answer whether a layout has tables from the pack and holds no list of layouts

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
With `--json`, `show` SHALL write one JSON object with exactly the two members `file` (the file facts) and `codeplug` (the render document, unchanged).

Tests: `the_json_has_the_two_members_and_the_codeplug_is_the_render_document`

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
The program SHALL add `radio-read` as a kit extension with OUT, `--allow-untested-model`, `--keep-packed` and `--json`, not offered over MCP. A usage error SHALL exit with 2, with no open. The system radio IO SHALL have a packet opener.

Tests: `the_help_lists_the_three_commands_and_says_that_ctrl_c_waits`, `radio_read_is_not_offered_over_mcp`, `an_existing_out_and_a_usage_error_open_no_device`, `the_io_has_a_packet_opener`, `the_manifest_has_usb`

#### Scenario: Usage error
- **WHEN** `radio-read` gets no OUT, an extra argument or an unknown option
- **THEN** the exit code is 2 and the fake opener records no open call

#### Scenario: System transport
- **WHEN** the system radio IO is made and the manifest is read
- **THEN** the IO has a packet opener, and `[dependencies]` holds the feature `usb`

#### Scenario: No MCP tool
- **WHEN** the tool tier of `radio-read` is asked
- **THEN** it is not offered

### Requirement: H13.20 Output and exit codes of radio-read
Progress SHALL go to stderr and a good read SHALL exit with 0. A driver error SHALL exit with the kit's code, as the kit's error object on stdout with `--json` and on stderr otherwise. A refusal for the family or the status SHALL exit with 4, and an image that is not good with 1. Text-mode errors SHALL leave stdout empty.

Tests: `a_failed_run_saves_nothing_and_exits_with_the_kits_code`, `an_untested_model_without_the_flag_is_refused_with_the_kit_style_error`

#### Scenario: Driver error
- **WHEN** the radio fails at the enter step
- **THEN** the exit code is the kit's, nothing goes to stdout in text mode, and the error on stderr names the step and the password hint
