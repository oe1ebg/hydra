## MODIFIED Requirements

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

### Requirement: H13.16 Streams and errors
The result of `show` SHALL go to stdout and an error to stderr. A local run SHALL write one line on stderr that says the output is private, holds names and contacts, and that `--shared` makes output for another person; a shared run writes none. No error SHALL hold content of the file. In text mode, the path in the error line SHALL be escaped by the rule of H13.14.

Tests: `the_notice_is_one_line_on_stderr_for_a_local_run_and_none_for_shared`

#### Scenario: Refusal
- **WHEN** a damaged file is shown with `--json`
- **THEN** stdout holds one object with exactly `code` and `message`, and neither member holds the path or file bytes
- **AND** the code is the pack's stable reason, or one of `file_not_read`, `not_a_regular_file` and `file_too_large`, and in text mode the path is in the stderr line only, quoted, with each character that does not print escaped (a path that is not valid UTF-8 is converted with replacement characters first)

Tests of this scenario: `a_refusal_gives_the_packs_reason_or_a_code_of_the_product_and_no_content`, `the_error_line_escapes_the_path_and_the_json_leaves_it_out`
