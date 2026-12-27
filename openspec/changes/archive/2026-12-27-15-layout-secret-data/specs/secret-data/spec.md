## Purpose

Hide the secret and private bytes of an image. The pack declares the ranges that hold them: whole nodes, spans inside
a node and one range in the image header. It computes the ranges of an image from its directory and hides them in
every output with the kit's marker `{"redacted": true}`. The option `reveal_hidden`, off by default, shows them in
local output only. Output for another person never shows a hidden range, and shows no content of a region with no
declared meaning: only its place and length. The saved image stays complete. The pack works on byte buffers only and
sends nothing. The command line flag, the meaning of the fields and the display name belong to later capabilities.

Source kind: "analysis of vendor files". The class and the status of each range are in the declaration. A range
whose meaning is not confirmed is hidden too.

## ADDED Requirements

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
- **THEN** the whole nodes are 1, 8, 40, 85, 101, 102, 103, 104, 105, 107, 114, 115, 124, 135, 161, 166, 167, 168, 169, 174, 265, 563, 569, 576 and 605
- **AND** node 161 is hidden as a whole in place of a span, and node 40 holds the radio id (unconfirmed)

#### Scenario: Spans
- **WHEN** the declarations are read
- **THEN** the spans are measured from the start of the record data of the node: node 1 at 0x358 (32 bytes) and 0x3C8 (32 bytes) for the first family only, node 1 at 0x34 (176 bytes), node 84 at 0x11 (3 bytes, the radio id) and node 508 at 0x28 (32 bytes) for every layout, and node 799 at 0x10 (6 bytes) for the first family only
- **AND** "every layout" means the first family, the older family and both older variants

#### Scenario: Header range
- **WHEN** the declarations are read
- **THEN** the serial number at image offset 0x5C (16 bytes) is the only range at a fixed image offset, and it ends before 0xC8

### Requirement: H11.2 Ranges of an image
The pack SHALL compute the hidden ranges of an image from its directory. A whole-node range covers the record data of the node inside the image, in every layout. A span applies only for a layout it is declared for and when the data length of the node is at least offset + length. A range never holds content.

Tests: `the_ranges_of_every_image_equal_its_manifest_entry`, `the_older_family_has_no_password_range_and_node_one_hides_those_bytes`

#### Scenario: Range data
- **WHEN** a range is computed
- **THEN** it names its class, its place (a node or the header), its position in the image and its length

#### Scenario: Every region kind
- **WHEN** the image with every region kind is read
- **THEN** it gives exactly the ranges of its MANIFEST entry at the expected image positions

#### Scenario: Absent and short nodes
- **WHEN** the listed nodes are absent, or a node is shorter than offset + length of its span
- **THEN** an absent listed node gives no range, a short span gives no range, only the header range and the whole-node ranges that apply are given, and there is no finding

#### Scenario: Older family and node 1
- **WHEN** the older-family image has bytes at 0x358 and 0x3C8 of node 1
- **THEN** no password range is computed, and those bytes are covered only by the whole node 1 range, so they are hidden by default and shown with `reveal_hidden`

#### Scenario: Layout not known
- **WHEN** the layout of an image is not known
- **THEN** nodes 1, 84, 161, 508 and 799 are hidden as whole nodes when they are present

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

### Requirement: H11.4 Reveal option
An explicit option `reveal_hidden` SHALL include the hidden ranges in local output. It is off by default. When it is on, the output SHALL state that hidden values are included. The command line flag that maps to the option belongs to `product-cli`.

Tests: `reveal_hidden_shows_the_ranges_and_says_so`

#### Scenario: Option on and off
- **WHEN** local output is made with and without `reveal_hidden`
- **THEN** with it, the output holds the range bytes and states that hidden values are included
- **AND** without it, the output holds the marker, no range bytes and no such statement

### Requirement: H11.5 Shared output
An output for another person (shared output) SHALL NOT hold a listed range, with or without `reveal_hidden`, and SHALL NOT state that hidden values are included. It SHALL show no content of a region with no declared meaning, in record data or in the image header: only its place and length, with no hex, no base64 and no hash.

Tests: `shared_output_never_holds_a_range_and_never_says_hidden_values_are_included`, `a_pattern_in_regions_with_no_declared_meaning_does_not_leave_shared_output`

#### Scenario: Planted pattern
- **WHEN** a known pattern sits in record bytes outside declared fields and in header bytes outside the directory values, the header values of H7.9 and the listed range
- **THEN** the shared output does not hold the pattern in any encoding, and it lists each such region by place and length

#### Scenario: Reveal option
- **WHEN** shared output is made with `reveal_hidden` on
- **THEN** it holds no byte of any range and no statement about hidden values

### Requirement: H11.6 Local output and the saved image
Local output SHALL show unknown bytes, but not the bytes of the listed ranges. The raw image that hydra saves SHALL stay complete. Layout resolution and range computation SHALL NOT change the image buffer.

Tests: `local_output_shows_unknown_bytes_outside_the_ranges_and_loses_no_byte`, `the_image_is_never_changed`

#### Scenario: Unknown bytes
- **WHEN** an image is output for local use with the default options
- **THEN** the unknown bytes outside every range are shown with their content, and each byte of the header and of the node data is covered once

#### Scenario: Unchanged image
- **WHEN** layout resolution, range computation and every output have run
- **THEN** the image buffer equals the input bytes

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
The generator of H8.10 SHALL also make synthetic images for every region kind, absent and short nodes, the older family with bytes at the first family's password offsets, a layout that is not known, cut record data and a planted pattern in regions with no declared meaning. The MANIFEST SHALL give the expected ranges.

Tests: `the_generator_makes_the_images_of_the_spec`, `the_ranges_of_every_image_equal_its_manifest_entry`

#### Scenario: Comparison
- **WHEN** the CI generates the folder again
- **THEN** a changed, missing or extra file fails the CI

#### Scenario: Image set
- **WHEN** the generator runs
- **THEN** the images hold every region kind, absent listed nodes, a node too short for its span, the older family with bytes at the first family's password offsets of node 1, a layout that is not known, cut record data and a planted pattern
- **AND** every byte is synthetic
