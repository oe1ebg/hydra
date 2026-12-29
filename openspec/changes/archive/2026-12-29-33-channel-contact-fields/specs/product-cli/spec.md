## MODIFIED Requirements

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
