## Purpose

Hide the secret and private bytes of an image. The pack declares the ranges that hold them: whole nodes, spans inside
a node and one range in the image header. It computes the ranges of an image from its directory and hides them in
every output with the kit's marker `{"redacted": true}`. The option `reveal_hidden`, off by default, shows them in
local output only. Output for another person never shows a hidden range, and shows no content of a region with no
declared meaning: only its place and length. The saved image stays complete. The pack works on byte buffers only and
sends nothing. The command line flag, the meaning of the fields and the display name belong to later capabilities.

Source kind: "analysis of vendor files". The class and the status of each range are in the declaration. A range
whose meaning is not confirmed is hidden too.

## Requirements

### Requirement: H11.1 Declared ranges
The pack SHALL declare the secret and private ranges for each layout, with their classes and statuses: whole nodes, spans inside a node and one range in the image header. The model code and the model string are not private. No password span is declared for the older family or its variants, because the place of their default passwords is not known.

Tests: `the_declared_list_has_the_expected_nodes_spans_and_header_range`, `the_spec_says_where_the_older_family_passwords_are_not_known`

#### Scenario: The list
- **WHEN** the declarations are read
- **THEN** the list equals the whole nodes, spans and header range above, each with a class and a status
- **AND** the only fixed image offset is the header range at 0x5C, which ends before 0xC8
- **AND** the header range is also a secret region of the kit's declarations in `spec/fields.json`

#### Scenario: Older family
- **WHEN** the list is read for the older family or a variant
- **THEN** it has no password span

#### Scenario: Whole nodes
- **WHEN** the declarations are read
- **THEN** the whole nodes are 1, 8, 40, 67, 85, 91, 101, 102, 103, 104, 105, 107, 114, 115, 124, 135, 161, 166, 167, 168, 169, 174, 265, 508, 521, 523, 563, 569, 576 and 605
- **AND** node 161 is hidden as a whole in place of a span, and node 40 holds the radio id (unconfirmed)
- **AND** by the owner's decision of 2026-12-27, nodes 67, 91, 508, 521 and 523 are hidden as whole nodes in every layout, because they can hold copies of hidden values; node 508 is hidden as a whole in place of its span at 0x28

Tests of this scenario: `the_nodes_that_can_hold_copies_are_hidden_as_a_whole_in_every_layout`

#### Scenario: Copies in other nodes
- **WHEN** a node that is not on the list holds the same bytes as a hidden range
- **THEN** local output shows them there, because ranges hide a place and not a value; shared output does not show them
- **AND** node 507 stays visible by the owner's decision of 2026-12-27: it holds a constant that is identical in many files

#### Scenario: Spans
- **WHEN** the declarations are read
- **THEN** the spans are measured from the start of the record data of the node: node 1 at 0x358 (32 bytes) and 0x3C8 (32 bytes) for the first family only, node 1 at 0x34 (176 bytes) and node 84 at 0x11 (3 bytes, the radio id) for every layout, and node 799 at 0x10 (6 bytes) for the first family only
- **AND** "every layout" means the first family, the older family and both older variants

#### Scenario: Classes and statuses
- **WHEN** the declarations are read
- **THEN** these are confirmed: node 8 (password), nodes 114 and 115 (key), nodes 101, 102, 103, 104, 105 and 107 (private), the spans of node 1 at 0x34 (identity), 0x358 and 0x3C8 (password), the span of node 799 (identity) and the header range (identity)
- **AND** these are unconfirmed: nodes 135, 174, 563, 569, 576 and 605 (key), nodes 1, 40 and 265 and the span of node 84 (identity), nodes 67, 85, 91, 124, 161, 166, 167, 168, 169, 508, 521 and 523 (private)
- **AND** for nodes 166 to 169 the place and the length are confirmed, but the content was not seen, so the status is unconfirmed

Tests of this scenario: `every_class_and_status_is_the_one_of_the_request`

#### Scenario: Header range
- **WHEN** the declarations are read
- **THEN** the serial number at image offset 0x5C (16 bytes) is the only range at a fixed image offset, and it ends before 0xC8

### Requirement: H11.2 Ranges of an image
The pack SHALL compute the hidden ranges of an image from its directory. A whole-node range covers the record data of the node inside the image, in every layout. A span applies only for a layout it is declared for, and its range is the part of the span that lies in the record data of the node. A range never holds content.

Tests: `the_ranges_of_every_image_equal_its_manifest_entry`, `the_older_family_has_no_password_range_and_node_one_hides_those_bytes`

#### Scenario: Range data
- **WHEN** a range is computed
- **THEN** it names its class, its place (a node or the header), its position in the image and its length

#### Scenario: Every region kind
- **WHEN** the image with every region kind is read
- **THEN** it gives exactly the ranges of its MANIFEST entry at the expected image positions

#### Scenario: Absent and short nodes
- **WHEN** the listed nodes are absent, or a node ends inside its span or before it
- **THEN** an absent listed node gives no range, a node that ends inside its span gives a range for the part of the span that exists, a node that ends before its span gives no range for it, and there is no finding
- **AND** this replaces the condition of the approved specification that the data length is at least offset + length, by the owner's decision of 2026-12-27

Tests of this scenario: `absent_nodes_give_no_range_and_short_nodes_hide_the_part_that_exists`

#### Scenario: Older family and node 1
- **WHEN** the older-family image has bytes at 0x358 and 0x3C8 of node 1
- **THEN** no password range is computed, and those bytes are covered only by the whole node 1 range, so they are hidden by default and shown with `reveal_hidden`

#### Scenario: Layout not known
- **WHEN** the layout of an image is not known
- **THEN** nodes 1, 84 and 799 (which hold a span) and the whole nodes are hidden as whole nodes when they are present

#### Scenario: Two ids that differ
- **WHEN** the id in the node table and the id in the node header differ, and one of them is a listed node or holds a declared span
- **THEN** the node is hidden as a whole, in every layout, and the range names the node by its id in the node table
- **AND** the output has the finding `node_id_mismatch` with the module id and the node table id, and no content

Tests of this scenario: `a_node_is_hidden_as_a_whole_when_one_of_its_two_ids_is_listed`, `a_flipped_bit_in_one_id_of_a_listed_node_shows_no_hidden_byte`

#### Scenario: Damage that is not covered
- **WHEN** damage hits the position of the module table, of a module or of a node table, or both ids of a node
- **THEN** a listed node can be read as another node, and local output can show its bytes; shared output shows no content of it

#### Scenario: Cut data
- **WHEN** the record data of a listed node passes the image end
- **THEN** its range covers only the bytes inside the image, and there is no panic

### Requirement: H11.3 Hidden by default
By default, every output SHALL hide every computed range with the kit's redaction marker `{"redacted": true}`. This covers decoded output, unknown-bytes output, findings and logs. A hidden value SHALL NOT appear in an error, a finding or a log line, in any audience or option.

Tests: `default_local_output_shows_the_marker_and_no_range_byte`, `a_field_or_unknown_entry_that_overlaps_a_range_shows_the_marker_with_place_and_length`, `no_error_or_finding_holds_a_range_byte`

#### Scenario: Default output
- **WHEN** an image is output for local use with the default options
- **THEN** the bytes of each range appear nowhere: not as hex, base64, text or hash, and the marker stands where a range was

#### Scenario: Overlap
- **WHEN** a decoded field or an unknown-bytes entry overlaps a range
- **THEN** it shows the marker for the overlapping bytes and keeps its place and length

#### Scenario: Errors and findings
- **WHEN** a finding or an error is shown
- **THEN** its text holds no byte of a range, also with `reveal_hidden` on

#### Scenario: Debug output
- **WHEN** an opened file, a directory, a node, a record or a decoded record is printed for debugging
- **THEN** it gives the lengths of the image, of the record data and of the entry slots, and no byte of them

Tests of this scenario: `debug_output_holds_no_record_bytes`

### Requirement: H11.4 Reveal option
An explicit option `reveal_hidden` SHALL include the hidden ranges in local output. It is off by default. When it is on, the output SHALL state that hidden values are included. The command line flag that maps to the option belongs to `product-cli`.

Tests: `reveal_hidden_shows_the_ranges_and_says_so`

#### Scenario: Option on and off
- **WHEN** local output is made with and without `reveal_hidden`
- **THEN** with it, the output holds the range bytes and states that hidden values are included
- **AND** without it, the output holds the marker, no range bytes and no such statement

### Requirement: H11.5 Shared output
An output for another person (shared output) SHALL NOT hold a listed range, with or without `reveal_hidden`, and SHALL NOT state that hidden values are included. It SHALL show no content of a region with no declared meaning, in record data or in the image header, and none of a declared record field (H10.11): only its place and length, with no hex, no base64 and no hash.

Tests: `shared_output_never_holds_a_range_and_never_says_hidden_values_are_included`

#### Scenario: Planted pattern
- **WHEN** a known pattern sits in record bytes outside declared fields and in header bytes outside the directory values, the header values of H7.9 and the listed range
- **THEN** the shared output does not hold the pattern in any encoding, and it lists each such region by place and length

Tests of this scenario: `a_pattern_in_regions_with_no_declared_meaning_does_not_leave_shared_output`

#### Scenario: Content of a node
- **WHEN** two images differ only in the record data of a node
- **THEN** their shared outputs are equal, and no record has a class (live, stale, empty or unlisted), because no word may depend on the content

Tests of this scenario: `shared_output_does_not_change_with_the_content_of_the_nodes`

#### Scenario: Reveal option
- **WHEN** shared output is made with `reveal_hidden` on
- **THEN** it holds no byte of any range and no statement about hidden values

#### Scenario: Declared record field
- **WHEN** a first-family image is output for another person
- **THEN** a declared field of a record shows its place and length only, with no value, no number and no name

Tests of this scenario: `shared_output_has_no_tables_and_no_content_of_a_declared_field`

### Requirement: H11.6 Local output and the saved image
Local output SHALL show unknown bytes, but not the bytes of the listed ranges and not those of H10.10. The raw image that hydra saves SHALL stay complete, and no computation SHALL change the image buffer. Every output SHALL have a limit for the bytes that no record holds. The render option `hide_unknown_content` SHALL be off by default (see the scenario below).

Tests: `local_output_shows_unknown_bytes_outside_the_ranges_and_loses_no_byte`, `the_render_options_are_off_by_default`

#### Scenario: Unknown bytes
- **WHEN** an image is output for local use with the default options
- **THEN** the unknown bytes outside every range, and outside the data of the five nodes of the tables, are shown with their content, and each byte of the header and of the node data is covered once
- **AND** the unknown bytes in the data of the five nodes of the first family show the marker with their place and length, and their unknown bits show the marker with their offset and mask

Tests of this scenario: `the_bytes_with_no_known_meaning_are_hidden_and_come_back_with_reveal`, `the_undecoded_bytes_of_each_of_the_five_nodes_are_hidden_also_outside_a_whole_record`

#### Scenario: Unknown bytes by place and length
- **WHEN** an image is output for local use with `hide_unknown_content` on
- **THEN** no unknown entry holds content or a zero flag, each entry keeps its name, offset and length, the place and the length of every byte stay covered, and each marker stays where it was
- **AND** the header fields `model_code`, `model_string` and `firmware_version` show for both audiences their name, offset and length, their text up to the first zero byte (none when that part is not ASCII) and the count of the bytes after it (`rest_length`), with no hex; a field that overlaps a hidden range keeps the marker
- **AND** with the option off, which is the default, the document is the same as before

Tests of this scenario: `the_option_that_hides_unknown_content_shows_place_and_length_only_and_keeps_the_marker`, `the_three_header_texts_show_text_up_to_the_first_zero_byte_and_the_rest_by_count_with_the_option_on`, `a_header_text_that_overlaps_a_hidden_range_keeps_the_marker_with_the_option_on`

#### Scenario: Output limit
- **WHEN** nodes that overlap have bytes that no record holds, so that they together need more than 65536 + 2 x image length units (22 units for each such node, plus these bytes)
- **THEN** each node that does not fit gives the finding `output_limit` with its module id and node id, and the output gives the place and the length of its bytes without the content, and the smaller nodes after it are still shown
- **AND** the limit equals the record limit of H8.8 and is a rule of the pack against hostile input; nodes that do not overlap never reach it

Tests of this scenario: `the_output_of_nodes_without_records_is_bounded_and_says_what_it_leaves_out`

#### Scenario: Unchanged image
- **WHEN** layout resolution, range computation and every output have run
- **THEN** the image buffer equals the input bytes

Tests of this scenario: `the_image_is_never_changed`

### Requirement: H11.7 Robust on byte buffers
Range computation and output SHALL work on byte buffers only, with no file, network, process or device I/O, and SHALL NOT panic on any input, including damaged directories.

Tests: `damaged_images_give_a_result_or_a_refusal_and_never_panic`, `the_new_modules_do_no_io`

#### Scenario: Damaged input
- **WHEN** the synthetic images are cut at many lengths and have single bytes flipped
- **THEN** each gives a range list and a document, or the refusal of H8, and there is no panic

#### Scenario: No I/O
- **WHEN** the source of the new modules is read
- **THEN** it uses no file, network, process or device API

### Requirement: H11.8 Synthetic images
The generator of H8.10 SHALL also make synthetic images for every region kind, absent and short nodes, both older variants, listed nodes with two ids that differ, the older family with bytes at the first family's password offsets, a layout that is not known, cut record data and a planted pattern in regions with no declared meaning. The MANIFEST SHALL give the expected ranges.

Tests: `the_generator_makes_the_images_of_the_spec`, `the_ranges_of_every_image_equal_its_manifest_entry`

#### Scenario: Comparison
- **WHEN** the CI generates the folder again
- **THEN** a changed, missing or extra file fails the CI

#### Scenario: Image set
- **WHEN** the generator runs
- **THEN** the images hold every region kind, absent listed nodes, a node too short for its span, both older variants with the nodes that hold a span, listed nodes with a damaged id, the older family with bytes at the first family's password offsets of node 1, a layout that is not known, cut record data and a planted pattern
- **AND** every byte is synthetic
