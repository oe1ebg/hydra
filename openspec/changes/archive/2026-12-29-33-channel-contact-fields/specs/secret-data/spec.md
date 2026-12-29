## MODIFIED Requirements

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
