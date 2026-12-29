## MODIFIED Requirements

### Requirement: H6.17 Output
After a good read, the text output SHALL be the five lines of H13.4, then `size:`, `saved to:`, with `--keep-packed` only `packed stream kept at:`, and a last line `note:`. `--json` SHALL give one object with exactly the members of H13.4, image_size, layout, image_file and, with `--keep-packed` only, packed_stream.

Tests: see the scenarios

#### Scenario: Members
- **WHEN** a good read runs with and without `--json` and with and without the flag
- **THEN** the text has `size: <size of H13.21>`, `saved to: <path of OUT>` and no layout line, and the JSON has image_size (the number of bytes), layout (the layout name of H13.21) and image_file; the packed path shows only with the flag

Tests of this scenario: `a_good_read_writes_the_image_and_leaves_no_packed_stream`, `json_has_exactly_the_members_and_keep_packed_keeps_both_files`, `a_good_read_of_the_listed_model_shows_the_tested_status_and_the_packed_line`

#### Scenario: Note
- **WHEN** a good read ends
- **THEN** the note says `this file can hold passwords, keys and the serial number: keep it private`, and with `--keep-packed` `these files can hold passwords, keys and the serial number: keep them private`; in JSON mode the note goes to stderr
