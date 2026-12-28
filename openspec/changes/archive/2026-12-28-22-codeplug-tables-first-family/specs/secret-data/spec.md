## MODIFIED Requirements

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
Local output SHALL show unknown bytes, but not the bytes of the listed ranges and not those of H10.10. The raw image that hydra saves SHALL stay complete, and no computation SHALL change the image buffer. Every output SHALL have a limit for the bytes that no record holds.

Tests: `local_output_shows_unknown_bytes_outside_the_ranges_and_loses_no_byte`, `the_output_of_nodes_without_records_is_bounded_and_says_what_it_leaves_out`, `the_image_is_never_changed`

#### Scenario: Unknown bytes
- **WHEN** an image is output for local use with the default options
- **THEN** the unknown bytes outside every range, and outside the data of the five nodes of the tables, are shown with their content, and each byte of the header and of the node data is covered once
- **AND** the unknown bytes in the data of the five nodes of the first family show the marker with their place and length

Tests of this scenario: `the_bytes_with_no_known_meaning_are_hidden_and_come_back_with_reveal`, `the_undecoded_bytes_of_each_of_the_five_nodes_are_hidden_also_outside_a_whole_record`

#### Scenario: Output limit
- **WHEN** nodes that overlap have bytes that no record holds, so that they together need more than 65536 + 2 x image length units (22 units for each such node, plus these bytes)
- **THEN** each node that does not fit gives the finding `output_limit` with its module id and node id, and the output gives the place and the length of its bytes without the content, and the smaller nodes after it are still shown
- **AND** the limit equals the record limit of H8.8 and is a rule of the pack against hostile input; nodes that do not overlap never reach it

#### Scenario: Unchanged image
- **WHEN** layout resolution, range computation and every output have run
- **THEN** the image buffer equals the input bytes
