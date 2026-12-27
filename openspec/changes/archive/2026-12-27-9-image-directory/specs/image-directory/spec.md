## Purpose

Read the directory inside an image: the header, the modules and the nodes. For each node the pack gives the record
count, the record length (from the image alone), the live records in logical order, and every record with its class
and its bytes. It resolves logical and physical positions to records. An inconsistent directory gives
findings and the rest is still read. The pack works on byte buffers only and sends nothing. The meaning of a node,
the inner structure of records, layout generations, decryption and the CLI belong to later capabilities.

Source kinds: "analysis of the vendor software" for confirmed layout facts, "analysis of checked vendor files" for
facts that files showed and no other source confirmed. Those are marked unconfirmed.

## ADDED Requirements

### Requirement: H8.1 Image header and directory format
The pack SHALL read the module count, the format flag and the module table position of an image, and SHALL return bit 0 of byte 0 as a raw flag. It SHALL report the narrow format as not supported. It SHALL refuse an image without ASCII RCDB at bytes 2 to 5, or shorter than 0xC8 bytes, with a stated reason.

Tests: `the_header_gives_the_manifest_values_and_the_raw_bit`, `the_narrow_format_is_not_supported_and_does_not_panic`, `no_magic_and_short_images_are_refused_with_their_own_reason`

#### Scenario: Header layout
- **WHEN** a synthetic wide image is read
- **THEN** the module count is in bits 1 to 3 of byte 0, the format flag is bit 0 of byte 1 and the module table position is the little-endian u32 at 0xC4, counted from byte 0 of the image (confirmed; source kind: analysis of the vendor software)

#### Scenario: Header facts
- **WHEN** a synthetic wide image is read
- **THEN** the module count, the format flag and the module table position are confirmed (source kind: analysis of the vendor software), and the raw bit 0 of byte 0 equals its MANIFEST entry
- **AND** the meaning of bit 0 of byte 0 is unconfirmed (source kind: analysis of checked vendor files)

#### Scenario: Wide and narrow format
- **WHEN** the format flag is 1
- **THEN** the image is the wide format, which every checked image has (source kind: analysis of checked vendor files)

#### Scenario: Narrow format
- **WHEN** an image has format flag 0, known only from analysis of the vendor software
- **THEN** it is refused with the reason `format_not_supported`, no module is given, and the pack does not panic

#### Scenario: Not an image
- **WHEN** a buffer has no RCDB at bytes 2 to 5, or is shorter than 0xC8 bytes
- **THEN** it is refused with the reason `not_an_image` or `too_short`

### Requirement: H8.2 Modules
In the wide format, the pack SHALL read the module table and the module headers. For each module it SHALL list the id, the position, the node count and the node data length, and SHALL keep module header bytes 4 to 11 and dword 0 as raw values.

Tests: `every_consistent_or_faulty_image_equals_its_manifest_entry`

#### Scenario: Module layout
- **WHEN** the module table is read
- **THEN** it has one 5-byte entry per module: a u8 module id and a little-endian u32 offset; the module starts at 0xC8 + offset; the module header is 20 bytes; its dword 0 holds the module id in byte 0 shifted right by 5 and the node count in bits 16 to 26; the u32 at +12 is the length of the node data; the u32 at +16 is the position of the node table, relative to the module start; the node data starts at module + 20 (confirmed; source kind: analysis of the vendor software)

#### Scenario: Module list
- **WHEN** a consistent synthetic image is read
- **THEN** the listed modules (id, position, node count, node data length) equal its MANIFEST entry, in table order (confirmed; source kind: analysis of the vendor software)

#### Scenario: Raw header bytes
- **WHEN** a module is listed
- **THEN** its raw header bytes 4 to 11 equal the bytes in the image

### Requirement: H8.3 Nodes and node header
The pack SHALL read the node table of each module and the 22-byte header of each node. For each node it SHALL list both node ids, N, L, the record length, the sub-node flag as a raw flag and the positions of the node and its records. It SHALL return the u32 values at +0x06 and +0x0A and all unnamed bits raw, and keep the directory order.

Tests: `a_sub_node_flag_does_not_change_the_record_count`, `nodes_in_table_order_need_not_follow_the_address_order`

#### Scenario: Node table
- **WHEN** a node table is read
- **THEN** it has node-count entries of 6 bytes, a little-endian u16 node id and a little-endian u32 offset, and the node starts at module start + 20 + offset (confirmed; source kind: analysis of the vendor software)

#### Scenario: Node header fields
- **WHEN** a node header is read
- **THEN** the u32 at +0x00 holds the node id in bits 0 to 10, the record count N in bits 16 to 26 and the sub-node flag in bit 31; the u32 at +0x04 holds the live count k in bits 0 to 10; the u32 at +0x0E is the data length L; the u32 at +0x12 is the offset of the entry table from the node start; the record data starts at +0x16 (confirmed; source kind: analysis of the vendor software)

#### Scenario: Unconfirmed values
- **WHEN** the u32 at +0x06 and the u32 at +0x0A are read
- **THEN** they are returned raw and equal the image bytes; that the first is always 0x20 and that the second is a value many nodes share, with an open meaning, is unconfirmed (source kind: analysis of checked vendor files)

#### Scenario: Sub-node flag
- **WHEN** a synthetic node has the sub-node flag set
- **THEN** the flag is given as set and N comes from bits 16 to 26 only, not N + 32768

#### Scenario: Bits without a name
- **WHEN** every bit without a name is set beside the 11-bit fields of the module header and the node header
- **THEN** the node count, the header node id, N and k do not change, and the raw values equal the image bytes (test: `bits_without_a_name_do_not_change_a_field_and_are_kept`)

#### Scenario: Header node id
- **WHEN** the node id of the header differs from the node id of the node table
- **THEN** both ids are given and there is no finding; that they always agree is unconfirmed (source kind: analysis of checked vendor files)

#### Scenario: Table order
- **WHEN** the node table order differs from the address order
- **THEN** the nodes are listed in table order and there is no finding; that the order need not be the address order is unconfirmed (source kind: analysis of checked vendor files)

### Requirement: H8.4 Record size from the image
The record length of a node SHALL be L divided by N, both read from the node header. It SHALL NOT come from the
model code, the model string, the node id or any table in the pack. All records of one node have this length. A
node with N = 0, L = 0 and k = 0 is an empty node: it has no records and gives no finding.

Tests: `the_record_length_comes_from_the_image_alone`, `an_empty_node_has_no_records_and_no_finding`

#### Scenario: Record length
- **WHEN** two synthetic images hold the same node id with different record lengths
- **THEN** each gives the record length of its MANIFEST entry (confirmed; source kind: analysis of the vendor software)

#### Scenario: Model independent
- **WHEN** two synthetic images differ only in the model code and the model string
- **THEN** they give the same directory listing

#### Scenario: Empty node
- **WHEN** a node has N = 0, L = 0 and k = 0
- **THEN** it is listed with no records and gives no finding; that rule is unconfirmed (source kind: analysis of checked vendor files)

### Requirement: H8.5 Live records
k is the number of live records. The pack SHALL read and check only the first k entries of the entry table, which name the live records in logical order, and keep the slots after them raw and unchecked. When k = 0 the table names no live record. The pack SHALL return the logical position (1-based) and the physical index of each live record.

Tests: `the_live_records_follow_the_entry_table_order`, `arbitrary_entry_slots_after_k_give_no_finding_and_are_kept`

#### Scenario: Entry table layout
- **WHEN** the entry table of a node is read
- **THEN** it starts at node start + the offset at +0x12, and each entry has 6 bytes: a little-endian u16 physical index and a little-endian u32 byte offset (confirmed; source kind: analysis of the vendor software)

#### Scenario: Entry table
- **WHEN** a synthetic node with k > 0 is read
- **THEN** the live records (logical position, physical index) equal its MANIFEST entry, in entry table order (confirmed; source kind: analysis of the vendor software)

#### Scenario: k is zero
- **WHEN** a node has k = 0 and N above 0
- **THEN** no record is live, no logical position resolves, and all N entry slots inside the image are given raw (test: `k_zero_gives_no_live_record_and_claims_nothing_about_content`)

#### Scenario: Entry table faults when k is zero
- **WHEN** a node has k = 0 and N above 0, and its entry table does not start inside the image
- **THEN** the finding `entry_table_outside` is given, as for k above 0 (test: `k_zero_with_the_table_outside_the_image_gives_a_finding`)
- **AND** a bad entry gives no finding, because no slot is among the first k entries

#### Scenario: Slots after k
- **WHEN** the entry slots after the first k hold arbitrary values
- **THEN** there is no finding and the raw bytes equal the image bytes
- **AND** that the checked tables have N entries, the k live ones first, then the free slots, together a permutation of all slots, is unconfirmed (source kind: analysis of checked vendor files)

### Requirement: H8.6 Records that are not live are kept
A record that is not live SHALL be classed empty when it is blank (all its bytes are 0x00 or all are 0xFF). Otherwise it SHALL be stale when k is above 0, and unlisted when k = 0. The pack SHALL return every record with its physical index, class and unchanged bytes. They SHALL be exactly its N records, except where H8.8 gives fewer.

Tests: `stale_and_empty_records_are_kept_and_cover_every_slot_once`, `the_same_records_with_k_one_are_live_stale_and_empty`

#### Scenario: Classes
- **WHEN** a consistent synthetic image is read
- **THEN** the physical indices of the stale, unlisted and empty records equal its MANIFEST entry; stale records are bytes left behind after a delete and occupy slots within the record count (confirmed; source kind: analysis of the vendor software)
- **AND** that a record of only 0x00 or only 0xFF is an empty slot is unconfirmed (source kind: analysis of checked vendor files)

#### Scenario: Unlisted records
- **WHEN** a node has k = 0 and a record with content
- **THEN** the record is classed unlisted, neither live nor stale, and there is no finding
- **AND** the meaning of such a record is unconfirmed: the checked files do not tell whether it is fixed data, a leftover or live (source kind: analysis of checked vendor files)

#### Scenario: Coverage
- **WHEN** the records of a node without a finding are listed
- **THEN** they cover each physical index 0 to N-1 exactly once, and the bytes of each record equal the image bytes at data position + index x record length

#### Scenario: Zero live record
- **WHEN** one of the first k entries names a record with all bytes 0x00
- **THEN** it is classed live, not empty

### Requirement: H8.7 Position resolution
The pack SHALL resolve a 1-based logical position n of a node to the physical index of entry table entry n-1. It
SHALL resolve a 1-based physical slot s to the record with physical index s-1. Position 0 and positions out of range
SHALL resolve to none and SHALL NOT panic; with k = 0 every logical position is out of range. Which field uses which
encoding is outside this capability.

Tests: `positions_resolve_and_out_of_range_gives_none`, `a_bad_entry_does_not_move_the_positions_after_it`

#### Scenario: Logical positions
- **WHEN** logical positions 1 to k are resolved (confirmed; source kind: analysis of the vendor software)
- **THEN** each gives the physical index of its MANIFEST entry

#### Scenario: Physical slots
- **WHEN** physical slots 1 to N are resolved
- **THEN** each gives the record of index slot-1

#### Scenario: Out of range
- **WHEN** position 0, k+1 or N+1 is resolved
- **THEN** the result is none and there is no panic

#### Scenario: Bad entry
- **WHEN** one of the first k entries has an index >= N or repeats an earlier index
- **THEN** its logical position resolves to none, and the entries after it keep their logical positions

### Requirement: H8.8 Inconsistent directory
A directory that is not consistent SHALL give a finding that names the kind, the module id and the node id where one applies, and the pack SHALL still read every other module and node. A node that has a finding keeps every byte that can be read. Records are not given when the record length is not defined. A cut record SHALL NOT be given.

Tests: `each_fault_image_gives_the_findings_of_its_manifest_entry`, `consistent_images_give_no_finding`, `the_same_node_id_in_two_modules_gives_no_finding`

#### Scenario: Finding kinds
- **WHEN** a directory is read
- **THEN** the finding kinds are: the module table does not end exactly at the image end (`module_table_end`); the module table is not fully inside the image (`module_table_outside`); a module (`module_outside_image`), node table (`node_table_outside`) or node header (`node_header_outside`) is outside the image; a node lies outside the node data of its module (`node_outside_module_data`); a node's record data is outside the image (`node_data_outside_image`); L does not divide by N (`length_not_divisible`); N = 0 with L above 0 (`empty_count_with_data`); the module id in the table differs from the module header (`module_id_mismatch`); a module id occurs twice (`module_id_duplicate`); a node id occurs twice inside one module (`node_id_duplicate`); k is greater than N, also when N = 0 (`live_count_exceeds_records`); the entry table is outside the image (`entry_table_outside`); one of the first k entries has an index >= N (`entry_index_out_of_range`), a duplicate index (`entry_index_duplicate`), or an offset that is not index x record length (`entry_offset_wrong`); the record limit is reached (`record_limit`)

#### Scenario: One fault each
- **WHEN** each synthetic fault image is read, at least one per finding kind
- **THEN** its findings (kind, module id, node id) equal its MANIFEST entry, and every module and node without a finding is listed as its MANIFEST entry gives it

#### Scenario: Empty node with a live count
- **WHEN** a node has N = 0, L = 0 and k above 0
- **THEN** the finding `live_count_exceeds_records` is given (test: `an_empty_node_with_a_live_count_gives_a_finding`)

#### Scenario: Cut record data
- **WHEN** the record data of a node passes the image end and L divides by N
- **THEN** the node gives the record length, every whole record inside the image, and all its data bytes inside the image as raw data; a record that is cut is not given as a record (test: `a_cut_node_gives_its_whole_records_and_every_byte_inside_the_image`)

#### Scenario: Raw data
- **WHEN** a node is listed, with or without a finding
- **THEN** its record data inside the image is given raw, also when L does not divide by N or N = 0 (test: `the_raw_data_of_a_faulty_node_is_kept`)

#### Scenario: Record limit
- **WHEN** nodes overlap or have records of zero length, so that the nodes of an image together need more than 65536 + 2 x image length units
- **THEN** each node that does not fit gives the finding `record_limit` and keeps its header values, record length and raw data, but gives no live entries and no records, and the smaller nodes after it are still read (test: `nodes_past_the_record_limit_give_a_finding_and_no_records`)
- **AND** a node needs 22 units, plus the larger of N and its data bytes inside the image, plus 6 x k; the limit is a rule of the pack against hostile input, not a fact of the format

#### Scenario: Known limits
- **WHEN** a directory has one of these faults
- **THEN** the pack gives no more than this: if a node table passes the image end, no node of that module is listed, also not the nodes whose entries are inside the image
- **AND** if k is greater than N, or k is above 0 and the entry table is outside the image, no record is classed live, so a live record can be classed stale or empty, and only the finding shows it
- **AND** only the node header is compared with the node data of the module, so record data that passes the end of the node data gives no finding, because it is unconfirmed that the node data length always includes it

#### Scenario: Entry faults
- **WHEN** one of the first k entries has an index >= N, a duplicate index or a wrong offset
- **THEN** the finding is given (confirmed; source kind: analysis of the vendor software)

#### Scenario: Unconfirmed rules
- **WHEN** the module table does not end at the image end, a node id occurs twice inside one module, or N = 0
- **THEN** the finding or the absence of one follows the rule of this requirement, and these rules are unconfirmed (source kind: analysis of checked vendor files)

#### Scenario: Same node id in two modules
- **WHEN** the same node id is in two modules
- **THEN** there is no finding

#### Scenario: Consistent image
- **WHEN** a consistent synthetic image is read
- **THEN** there is no finding

### Requirement: H8.9 Robust on byte buffers
The directory reader SHALL work on byte buffers only, with no file, network, process or device I/O, and it SHALL
NOT panic on any input. It SHALL NOT interpret the content of any record.

Tests: `truncations_and_byte_flips_never_panic`, `the_directory_module_does_no_io`

#### Scenario: Damaged input
- **WHEN** consistent synthetic images are cut at many lengths and have single bytes flipped
- **THEN** each gives a result or a refusal and there is no panic

#### Scenario: No I/O
- **WHEN** the source of the directory module is read
- **THEN** it uses no file, network, process or device API

### Requirement: H8.10 Synthetic images
An independent generator, in Python with the standard library only and without pack code, SHALL make the test images and a MANIFEST in `conformance/directory/`. The CI SHALL generate the folder again and fail on any difference. The vendor-file comparison SHALL stay unchanged.

Tests: `the_generated_images_are_synthetic`, and the CI step "conformance files (image directory)"

#### Scenario: Image set
- **WHEN** the generator runs
- **THEN** the images include consistent directories, k = 0 nodes with blank records, with content and with both, the same record bytes with k = 0 and with k = 1, a node with the sub-node flag set, an empty node, a node whose header id differs from its table id, the same node id in two modules, entry slots after k with arbitrary values, stale, unlisted and empty records, out-of-order nodes, two record lengths for one node id, a narrow-format image, bits without a name set beside the 11-bit fields, and at least one image for each finding kind of H8.8

#### Scenario: CI comparison
- **WHEN** the CI generates the folder into a scratch directory
- **THEN** a changed, missing or extra file fails the CI

#### Scenario: Vendor files
- **WHEN** the new folder is present
- **THEN** the vendor-file comparison and its tests still pass

#### Scenario: Synthetic
- **WHEN** an image is generated
- **THEN** it holds no real radio data, and every model text in it is synthetic
