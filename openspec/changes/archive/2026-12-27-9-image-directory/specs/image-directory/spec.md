## Purpose

Read the directory inside an image: the header, the modules and the nodes. For each node the pack gives the record
count, the record length (from the image alone), the live records in logical order, and every stale and empty
record with its bytes. It resolves logical and physical positions to records. An inconsistent directory gives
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
- **THEN** it is refused with the reason "directory format not supported", no module is given, and the pack does not panic

#### Scenario: Not an image
- **WHEN** a buffer has no RCDB at bytes 2 to 5, or is shorter than 0xC8 bytes
- **THEN** it is refused, each case with its own reason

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

#### Scenario: Header node id
- **WHEN** the node id of the header differs from the node id of the node table
- **THEN** both ids are given and there is no finding; that they always agree is unconfirmed (source kind: analysis of checked vendor files)

#### Scenario: Table order
- **WHEN** the node table order differs from the address order
- **THEN** the nodes are listed in table order and there is no finding; that the order need not be the address order is unconfirmed (source kind: analysis of checked vendor files)

### Requirement: H8.4 Record size from the image
The record length of a node SHALL be L divided by N, both read from the node header. It SHALL NOT come from the
model code, the model string, the node id or any table in the pack. All records of one node have this length. A
node with N = 0 and L = 0 is an empty node: it has no records and gives no finding.

Tests: `the_record_length_comes_from_the_image_alone`, `an_empty_node_has_no_records_and_no_finding`

#### Scenario: Record length
- **WHEN** two synthetic images hold the same node id with different record lengths
- **THEN** each gives the record length of its MANIFEST entry (confirmed; source kind: analysis of the vendor software)

#### Scenario: Model independent
- **WHEN** two synthetic images differ only in the model code and the model string
- **THEN** they give the same directory listing

#### Scenario: Empty node
- **WHEN** a node has N = 0 and L = 0
- **THEN** it is listed with no records and gives no finding; that rule is unconfirmed (source kind: analysis of checked vendor files)

### Requirement: H8.5 Live records
When k > 0, the pack SHALL read and check only the first k entries of the entry table, which name the live records in logical order, and keep the slots after them raw and unchecked. When k = 0 every record is live in physical order. It SHALL return the logical position (1-based) and the physical index of each live record.

Tests: `the_live_records_follow_the_entry_table_order`, `arbitrary_entry_slots_after_k_give_no_finding_and_are_kept`

#### Scenario: Entry table layout
- **WHEN** k > 0
- **THEN** the entry table starts at node start + the offset at +0x12, and each entry has 6 bytes: a little-endian u16 physical index and a little-endian u32 byte offset (confirmed; source kind: analysis of the vendor software)

#### Scenario: Entry table
- **WHEN** a synthetic node with k > 0 is read
- **THEN** the live records (logical position, physical index) equal its MANIFEST entry, in entry table order (confirmed; source kind: analysis of the vendor software)

#### Scenario: k is zero
- **WHEN** a node has k = 0
- **THEN** all N records are live in physical order, also when all their bytes are 0x00 (confirmed; source kind: analysis of the vendor software)

#### Scenario: Slots after k
- **WHEN** the entry slots after the first k hold arbitrary values
- **THEN** there is no finding and the raw bytes equal the image bytes
- **AND** that the checked tables have N entries, the k live ones first, then the free slots, together a permutation of all slots, is unconfirmed (source kind: analysis of checked vendor files)

### Requirement: H8.6 Stale and empty records kept
Only a record that is not live SHALL be classed: empty when all its bytes are 0x00 or all are 0xFF, stale otherwise. The pack SHALL return every record of every node with its physical index, class and bytes, unchanged. The live, stale and empty records of a node together SHALL be exactly its N records.

Tests: `stale_and_empty_records_are_kept_and_cover_every_slot_once`, `k_zero_gives_every_record_live_also_when_all_bytes_are_zero`

#### Scenario: Classes
- **WHEN** a consistent synthetic image is read
- **THEN** the physical indices of the stale records and of the empty records equal its MANIFEST entry; stale records are bytes left behind after a delete and occupy slots within the record count (confirmed; source kind: analysis of the vendor software)

#### Scenario: Coverage
- **WHEN** the records of a node are listed
- **THEN** they cover each physical index 0 to N-1 exactly once, and the bytes of each record equal the image bytes at data position + index x record length

#### Scenario: Zero live record
- **WHEN** a live record has all bytes 0x00
- **THEN** it is classed live, not empty

### Requirement: H8.7 Position resolution
The pack SHALL resolve a 1-based logical position n of a node to the physical index of entry table entry n-1, and
for a node with k = 0 to physical index n-1. It SHALL resolve a 1-based physical slot s to the record with physical
index s-1. Position 0 and positions out of range SHALL resolve to none and SHALL NOT panic. Which field uses which
encoding is outside this capability.

Tests: `positions_resolve_and_out_of_range_gives_none`

#### Scenario: Logical positions
- **WHEN** logical positions 1 to k are resolved (confirmed; source kind: analysis of the vendor software)
- **THEN** each gives the physical index of its MANIFEST entry

#### Scenario: Physical slots
- **WHEN** physical slots 1 to N are resolved
- **THEN** each gives the record of index slot-1

#### Scenario: Out of range
- **WHEN** position 0, k+1 or N+1 is resolved
- **THEN** the result is none and there is no panic

### Requirement: H8.8 Inconsistent directory
A directory that is not consistent SHALL give a finding that names the kind, the module id and the node id where one applies, and the pack SHALL still read every other module and node. A node that has a finding keeps every byte that can be read. Records are not given when the record length is not defined.

Tests: `each_fault_image_gives_the_findings_of_its_manifest_entry`, `consistent_images_give_no_finding`, `the_same_node_id_in_two_modules_gives_no_finding`

#### Scenario: Finding kinds
- **WHEN** a directory is read
- **THEN** the finding kinds are: the module table does not end exactly at the image end; the module table is not fully inside the image; a module, node table or node header is outside the image; a node lies outside the node data of its module; a node's record data is outside the image; L does not divide by N; N = 0 with L above 0; the module id in the table differs from the module header; a module id occurs twice; a node id occurs twice inside one module; k is greater than N; the entry table is outside the image; one of the first k entries has an index >= N, a duplicate index, or an offset that is not index x record length

#### Scenario: One fault each
- **WHEN** each synthetic fault image is read, one per fault kind
- **THEN** its findings (kind, module id, node id) equal its MANIFEST entry, and every module and node without a finding is listed as its MANIFEST entry gives it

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
- **THEN** the images include consistent directories, k = 0 nodes, a node with the sub-node flag set, an empty node, a node whose header id differs from its table id, the same node id in two modules, entry slots after k with arbitrary values, stale and empty records, out-of-order nodes, two record lengths for one node id, a narrow-format image and one image for each finding kind of H8.8

#### Scenario: CI comparison
- **WHEN** the CI generates the folder into a scratch directory
- **THEN** a changed, missing or extra file fails the CI

#### Scenario: Vendor files
- **WHEN** the new folder is present
- **THEN** the vendor-file comparison and its tests still pass

#### Scenario: Synthetic
- **WHEN** an image is generated
- **THEN** it holds no real radio data, and every model text in it is synthetic
