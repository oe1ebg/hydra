# codeplug-tables Specification

## Purpose

Decode the channels, contacts and zones of an image of the first family into tables. The tables are in local
output only. A table lists the live records of its node in logical order. Each field has its decoded value and
its status. A value that does not decode, or is not in its list, shows its stored form and a mark. A reference
shows its target or its stored number and a mark. Only the layout `first_family` has declared fields.
Fields with no known meaning stay unknown bytes, and local output hides them until the owner decides otherwise.
The module works on byte buffers only and sends nothing.

Source kind: "analysis of vendor files". The kit's dictionary is `spec/fields.json`.

## Requirements

### Requirement: H10.1 Declared fields
The pack SHALL declare each field of nodes 38, 39, 704, 36 and 35 of the first family once, with key, node, offset, width, byte order, type, values, status and source kind "analysis of vendor files". The kit's dictionary holds what it can express. The repeated member entries of node 35 are declared in the layout module only. For all five nodes, a field that does not fit entirely into its record SHALL be absent.

Tests: `the_dictionary_declares_each_field_once_and_equals_the_code_table`

#### Scenario: Dictionary and code table
- **WHEN** the dictionary and the code table are read
- **THEN** each field is in the dictionary once and its node, offset, width, type, status and source kind equal the code table
- **AND** the member entries are in no dictionary entry

#### Scenario: Fields and statuses
- **WHEN** the declarations are read
- **THEN** node 38 name (+0, 32 bytes), node 39 name (+0, 32 bytes) and node 704 name (+4, 32 bytes) are confirmed
- **AND** node 36 has name (+0, 32 bytes, confirmed), member count (+0x20, u16 little endian, confirmed), cache first member (+0x22, unconfirmed), cache first member kind (+0x24, 0 digital and 1 analog, unconfirmed) and cache second member (+0x26, 0 is none, unconfirmed)
- **AND** node 35 has own slot (+0, unconfirmed), member count (+4, confirmed), data bytes (+6, unconfirmed), total size (+10, unconfirmed) and the member entries (u16 position, u16 kind, confirmed)
- **AND** the bytes of node 35 at +2, +8 and +12 are in no field

Tests of this scenario: `the_statuses_and_places_are_those_of_the_request`

### Requirement: H10.2 Other layouts
Only the layout `first_family` SHALL have declared fields and tables. For the older family, variants A and B and a layout that is not known, the document of `render` SHALL equal the document made with no declared fields, and SHALL have no member `tables`.

Tests: `only_the_first_family_gets_tables_and_fields`

#### Scenario: Other layout
- **WHEN** an image of another layout is output for any audience, with or without `reveal_hidden`
- **THEN** the document has no member `tables`, each record has no declared field, and its unknown bytes equal those of a record decoded with no fields

### Requirement: H10.3 The tables member
Local output for a first-family image SHALL have a member `tables` with `digital_channels` (node 38), `analog_channels` (node 39), `contacts` (node 704) and `zones` (nodes 36 and 35). Each entry SHALL hold its logical position, its physical index and its decoded fields with their status. All other members stay.

Tests: `the_tables_of_every_image_equal_its_manifest_entry`, `local_output_keeps_every_other_member_with_place_and_length`

#### Scenario: Tables of an image
- **WHEN** the image with every field at a distinct value is output for local use
- **THEN** the four tables equal the MANIFEST entry
- **AND** the members header, modules, nodes, findings and records are present with their place and length

### Requirement: H10.4 Live records only
A table SHALL list the live records of its node (H8.5) in logical order and no other record. Stale, unlisted and empty records SHALL stay in the node listing and SHALL be in no table. A node with k = 0 and an absent node SHALL give an empty table.

Tests: `a_table_lists_the_live_records_in_logical_order_and_no_other`, `a_node_with_k_zero_or_no_node_gives_an_empty_table`

#### Scenario: Order and stale records
- **WHEN** the live records are out of physical order and stale records have other content
- **THEN** the table order equals the entry table order, and no name of a stale record is in a table

#### Scenario: No live record
- **WHEN** a node has k = 0
- **THEN** its table is empty, and its records still appear in the node listing

### Requirement: H10.5 Names
A name SHALL be decoded as UTF-16 little endian up to the first 0x0000 unit, or as 16 units when there is no terminator. A name that is not valid UTF-16, or that has a control character, SHALL be shown as hex with a mark, so that text output holds no raw control character. Non-zero bytes after the terminator SHALL be marked and kept in local output.

Tests: `names_decode_up_to_the_terminator_or_16_units`, `a_name_that_does_not_decode_shows_hex_and_a_mark`

#### Scenario: Names
- **WHEN** names of 16 characters, shorter names, names with an unpaired surrogate, with a control character and with bytes after the terminator are decoded
- **THEN** each shows its text, or its hex with its mark
- **AND** the marks are `not_decoded` (unpaired surrogate), `control_character` (U+0000 to U+001F, U+007F, U+0080 to U+009F) and `bytes_after_terminator`

### Requirement: H10.6 Values outside their list
A value outside its known value list or range SHALL be shown as its stored number with the mark `not_known`. It SHALL NOT be replaced by a default.

Tests: `a_value_outside_its_list_shows_the_stored_number_and_a_mark`

#### Scenario: Unknown kind
- **WHEN** a member kind is 2 or a cache kind is 0xFFFF
- **THEN** the stored number and the mark `not_known` are shown, and no label

### Requirement: H10.7 Zones
A zone SHALL take its name and count from the live node 36 record, and its members from the node 35 record at the same physical index (unconfirmed, and marked so). The node 36 count is authoritative. Member i (from 1) is read from entry 2i-1; entry 2i is its copy. A zone lists only the members that fit, and marks each difference.

Tests: `zones_take_their_members_from_the_list_with_the_same_physical_index`, `zone_counts_are_authoritative_and_bounded_by_the_record`

#### Scenario: Counts
- **WHEN** zones have no member, 448 members, a count larger than the record, differing counts or a differing copy, or no member list
- **THEN** count 0 gives no member, and a count c fits when 14 + 4 x (2c - 1) is at most the record length, so 448 members fit in 3598 bytes
- **AND** a larger count lists the members that fit and marks the zone `count_exceeds_record`
- **AND** differing counts mark the zone `member_count_differs`, a differing copy marks the member `copy_differs`, and a missing list marks the zone `member_list_absent` with no members
- **AND** there is no panic

### Requirement: H10.8 References
Each reference field SHALL declare its target table, whether it holds a logical position or a physical slot, its first number and its values for none. A reference SHALL show its stored number and, when it resolves through H8.7, the target table, position, physical index and name. A reference that does not resolve SHALL show its stored number and the mark `not_resolved`. It SHALL NOT be guessed.

Tests: `a_reference_shows_its_target_or_the_stored_number_and_the_not_resolved_mark`

#### Scenario: Resolved and not resolved
- **WHEN** a member points to a live channel, to position 0, to k + 1 beside a stale record, or has an unknown kind
- **THEN** the first shows the channel's position, index and name, the others show the stored number and `not_resolved`, and no name of a stale record

#### Scenario: Zone member declaration
- **WHEN** the declaration of a zone member is read
- **THEN** it is a 1-based logical position in node 38 (kind 0) or node 39 (kind 1), with no value for none
- **AND** the cache fields of node 36 are shown as numbers and are not resolved

#### Scenario: Analog kind
- **WHEN** a member has the kind 1
- **THEN** it resolves in the analog table and not in the digital table

### Requirement: H10.9 Hidden names
A field that overlaps a hidden range SHALL show the kit's marker `{"redacted": true}` with its place and length, also in `tables` and as the name of a reference target. With `reveal_hidden` on, local output SHALL show the value as in H11.4.

Tests: `a_hidden_name_shows_the_marker_also_as_the_name_of_a_target`

#### Scenario: Hidden node
- **WHEN** node 38 is hidden as a whole
- **THEN** each channel name in `tables` and each member target name shows the marker, and no name is in the output in any encoding
- **AND** with `reveal_hidden` the names appear and the document says that hidden values are included

#### Scenario: Hidden zone nodes
- **WHEN** node 36 or node 35 is hidden as a whole
- **THEN** with node 36 hidden each zone has the mark `members_hidden` and no members
- **AND** with node 35 hidden the position and the kind of each member show the marker, with no target

Tests of this scenario: `a_hidden_zone_node_hides_the_count_the_members_and_their_targets`

### Requirement: H10.10 Undecoded bytes
Until the facts for the secret ranges of these records arrive, local output SHALL hide the bytes with no known meaning in the data of nodes 38, 39, 704, 36 and 35 of the first family with the kit's marker, and show their place and length. Decoded fields SHALL stay visible, and counted members in `tables`. `reveal_hidden` SHALL show the hidden bytes as in H11.4. The raw image SHALL NOT change.

Tests: `the_bytes_with_no_known_meaning_are_hidden_and_come_back_with_reveal`

#### Scenario: Hidden by default
- **WHEN** a first-family image is output for local use
- **THEN** each unknown piece in these records shows the marker, its place and its length
- **AND** with `reveal_hidden` it shows its content

#### Scenario: Bytes outside a whole record
- **WHEN** the layout is `first_family`, and one of these nodes has bytes that no whole record holds (record count 0, a length that does not divide, or a record that passes the image end), or only one of the two ids of a node is one of the five
- **THEN** its unknown bytes show the marker, their place and their length, and `reveal_hidden` shows each byte

Tests of this scenario: `the_undecoded_bytes_of_each_of_the_five_nodes_are_hidden_also_outside_a_whole_record`

#### Scenario: Damage that is not covered
- **WHEN** damage hits the record count, the data length or the node table id of one of these nodes that occurs once, so that the layout is `not_known`
- **THEN** nothing of this requirement applies (H10.2), and local output shows the undecoded bytes of all five nodes, also without `reveal_hidden`
- **AND** when damage hits the position of the module table, of a module, of a node table or of a node, or both ids of a node, the node can be no longer recognised, and local output can show its undecoded bytes as those of another node
- **AND** a wrong position, count or length can put undecoded bytes in the place of a declared field or a counted member, and local output shows them

Tests of this scenario: `only_the_first_family_gets_tables_and_fields` for the layout that is not known; no test for the rest

#### Scenario: Member entries
- **WHEN** a zone lists its counted members
- **THEN** `tables` shows each member from its first stored copy, and the record of node 35 shows the marker for all its entries
- **AND** a copy that differs has the mark `copy_differs`, and its value shows only with `reveal_hidden`

Tests of this scenario: `zone_counts_are_authoritative_and_bounded_by_the_record`, `the_undecoded_bytes_of_each_of_the_five_nodes_are_hidden_also_outside_a_whole_record`

### Requirement: H10.11 Shared output
Shared output SHALL have no member `tables` and SHALL show no content of a record, also not of a declared field: only the place and the length. The declared header fields SHALL stay as they are.

Tests: `shared_output_has_no_tables_and_no_content_of_a_declared_field`

#### Scenario: No content
- **WHEN** a first-family image is output for another person, with or without `reveal_hidden`
- **THEN** the output holds no name, number or position of a record in any encoding
- **AND** two images that differ only in record content give equal outputs

### Requirement: H10.12 Robust on byte buffers
Table decoding SHALL NOT panic on any input. The size of `tables` SHALL be bounded by one entry for each live record that H8.8 admits, and a zone member list by the entries that fit in its record. Errors, findings and debug output SHALL hold no record content. The module SHALL do no file, network, process or device I/O.

Tests: `damaged_images_give_a_document_or_a_refusal_and_never_panic`, `the_new_types_show_no_record_byte_in_debug_and_the_module_does_no_io`

#### Scenario: Damaged input
- **WHEN** the synthetic images are cut at many lengths and have single bytes flipped
- **THEN** each gives a document or the refusal of H8, and no panic, and the entries never exceed the live records

#### Scenario: No I/O
- **WHEN** the source of the module is read
- **THEN** it uses no file, network, process or device API

### Requirement: H10.13 Synthetic images
The generator of H8.10 SHALL make synthetic first-family images with its own copy of the field facts, without reading the pack, and the MANIFEST SHALL hold the expected tables.

Tests: `the_generator_makes_the_images_of_the_spec`, `the_tables_of_every_image_equal_its_manifest_entry`

#### Scenario: Regeneration
- **WHEN** the generator runs again
- **THEN** each file and the MANIFEST are the same, and the tables of each image equal its MANIFEST entry

#### Scenario: Cases
- **WHEN** the images are read
- **THEN** they cover every declared field at a distinct value, live records out of physical order, stale records, a node with k = 0, references that resolve and that do not, a value outside its list, names that do not decode, a control character, and zones with no member, with 448 members, with a count larger than the record, and with differing counts and copies
