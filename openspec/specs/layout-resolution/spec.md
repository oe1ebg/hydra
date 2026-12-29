## Purpose

Name the layout of an image: the first family, the older family, variant A or variant B of the older family, or not
known. The pack decides it from the node directory alone: the node ids and the record lengths of five deciding
nodes. A layout that is not known, or a variant, gives a finding and no refusal. A record that is shorter than its
layout has absent fields, not zero fields, and the bytes that no field explains are kept as unknown bytes. The pack
works on byte buffers only and sends nothing. The meaning of the fields, the tables and the CLI belong to later
capabilities.

Source kind: "analysis of vendor files". The first family and the older family are confirmed. Variants A and B are
unconfirmed. The kit's layout declarations are in `spec/fields.json`.

## Requirements

### Requirement: H9.1 Declared layouts
The pack SHALL declare four layouts in the kit's layout declarations: the first family, the older family, and variants A and B of the older family. Each layout SHALL state the record length of nodes 38, 39, 36 and 35 and of its contacts node (node 704 or node 42), each fact with its status and the source kind "analysis of vendor files".

Tests: `the_four_layouts_are_declared_with_their_lengths_and_status`, `the_kit_declarations_equal_the_code_table`

#### Scenario: Lengths
- **WHEN** the declarations are read
- **THEN** the record lengths of nodes 38/39/contacts/36/35 are 120/100/704:160/40/3598 for the first family, 96/100/42:48/40/3598 for the older family, 80/76/42:48/40/3598 for variant A and 84/76/42:48/40/3598 for variant B

#### Scenario: Status
- **WHEN** the declarations are read
- **THEN** the first family and the older family are confirmed, and variants A and B are unconfirmed

#### Scenario: Meaning of the nodes
- **WHEN** the spec is read
- **THEN** node 38 holds digital channels, node 39 analog channels, node 36 zone names and node 35 zone member lists, and node 35 has the sub-node flag (confirmed)
- **AND** other nodes also differ between the families, but they do not decide the layout

#### Scenario: Contacts node
- **WHEN** the declarations are read
- **THEN** the first family has the contacts node 704, and the older family and both variants have the contacts node 42

### Requirement: H9.2 Layout from the directory
The pack SHALL name the layout of an image from its node directory alone: the record length (H8.4) of nodes 38, 39, 36, 35 and the contacts node. A layout matches only when all five are present with exactly the declared lengths. Any other mixture is "not known". The decision SHALL NOT use the model code, the model string, the image size or a record count.

Tests: `every_image_gives_the_layout_of_its_manifest_entry`, `model_size_and_record_counts_do_not_change_the_layout`

#### Scenario: Each row
- **WHEN** a synthetic image has the deciding nodes of one row
- **THEN** the pack names that layout

#### Scenario: A mixture
- **WHEN** one deciding length is changed, a deciding node is absent, node 704 and node 42 are both present, or the lengths come from two rows
- **THEN** the layout is not known

#### Scenario: Independence
- **WHEN** two images differ only in the model code, the model string, the image size and the record counts of the deciding nodes
- **THEN** they give the same layout

#### Scenario: Directory findings
- **WHEN** the directory of an image gives findings (H8.8)
- **THEN** the layout is still decided from the nodes that have a defined record length

#### Scenario: Absent node
- **WHEN** a deciding node has no defined record length (for example N = 0)
- **THEN** it does not match a declared length, so the layout that needs it does not match

Tests of this scenario: `a_deciding_node_without_a_record_length_counts_as_absent`

#### Scenario: Both contacts nodes
- **WHEN** node 704 and node 42 are both in the directory, also when one of them has no records (N = 0)
- **THEN** the layout is not known

Tests of this scenario: `a_contacts_node_without_records_beside_the_other_one_gives_not_known`

### Requirement: H9.3 Layout not known
A layout that is not known SHALL give the finding `layout_not_known` and SHALL NOT refuse the image. The directory listing of H8 SHALL stay the same as without layout resolution.

Tests: `a_mixture_gives_not_known_and_no_refusal`, `known_layouts_give_no_layout_not_known`

#### Scenario: Unknown mixture
- **WHEN** an image with an unknown mixture is read
- **THEN** it gives exactly one `layout_not_known` finding, no refusal, and its listing equals its MANIFEST entry

### Requirement: H9.4 Layout variant
A layout variant SHALL give the finding `layout_variant`, which names the variant (A or B) and its family, and states that the variant is unconfirmed. The finding SHALL hold no record bytes.

Tests: `a_variant_gives_one_finding_with_its_name_family_and_status`

#### Scenario: Variants
- **WHEN** the image of variant A or variant B is read
- **THEN** it gives one `layout_variant` finding that names the variant, the older family and the status unconfirmed
- **AND** the images of the first family and of the older family give no such finding

### Requirement: H9.5 Shorter records
When a record is shorter than the record of its declared layout, a field that does not fit entirely into the record SHALL be absent, not zero and not partly decoded. This rule is unconfirmed and limited to nodes 38 and 39. The meaning of the fields is in H10.

Tests: `a_field_across_the_record_end_is_absent_and_the_others_keep_their_offsets`, `a_field_of_zero_bytes_and_an_absent_field_are_told_apart`

#### Scenario: Field across the end
- **WHEN** a synthetic field is declared across the end of an 80-byte record
- **THEN** the field is absent, and a field that ends at or before byte 80 is decoded at the same offset as in the 96-byte record

#### Scenario: Zero and absent
- **WHEN** a field of zero bytes and an absent field are decoded
- **THEN** the output tells them apart

#### Scenario: Prefix rule
- **WHEN** a short record of node 38 or node 39 of a variant is decoded
- **THEN** it is a prefix of the full record of its family, and the fields that fit are at the same offsets (unconfirmed)

### Requirement: H9.6 Unknown bytes
Bytes of a record that no field explains SHALL be kept without loss and reported as unknown bytes through the kit's unknown-bytes support. The pack SHALL NOT add its own copy of a kit layer. Unused bits of a partly decoded byte SHALL be reported as unknown bits, with offset and mask. The declared fields, the unknown bits and the unknown bytes of a record together SHALL give back every byte of the record.

Tests: `declared_fields_and_unknown_bytes_give_back_every_record`

#### Scenario: Whole record
- **WHEN** a record is decoded with its declared fields
- **THEN** the field bytes and the unknown bytes, put back at their offsets, equal the record
- **AND** with no field declared for a node, every byte of its records is unknown bytes
- **AND** the bytes after the last field that fits in a short record are unknown bytes

#### Scenario: Cut record
- **WHEN** a node 38 record is shorter than its name field
- **THEN** the name is absent, not a zero name

Tests of this scenario: `declared_fields_and_unknown_bytes_give_back_every_record_of_the_first_family`

#### Scenario: Unknown bits
- **WHEN** a record of node 38, 39 or 704 is decoded, or a short record
- **THEN** the field bits, the unknown bits and the unknown bytes, put back at their offsets, equal the record, and no bit is claimed twice
- **AND** byte +0x37 of node 38 gives unknown bits with the mask 0xF0
- **AND** in a short record, each field that does not fit entirely is absent, and the bytes after the last field that fits are unknown

Tests of this scenario: `unknown_bits_and_a_short_record_give_back_every_byte`

### Requirement: H9.7 Robust on byte buffers
Layout resolution SHALL work on byte buffers only, with no file, network, process or device I/O, and it SHALL NOT panic on any input, including damaged directories.

Tests: `layout_resolution_never_panics_and_does_no_io`

#### Scenario: Damaged input
- **WHEN** the synthetic images are cut at many lengths and have single bytes flipped
- **THEN** each gives a layout result or the refusal of H8, and there is no panic

#### Scenario: No I/O
- **WHEN** the source of the layout module is read
- **THEN** it uses no file, network, process or device API

### Requirement: H9.8 Synthetic images
The generator of H8.10 SHALL also make these images: one for each layout row, one with an unknown mixture of each kind, and images that differ only in the model code, the model string, the image size and the record counts. The MANIFEST SHALL give the expected layout and finding of each. Every byte SHALL be synthetic.

Tests: `every_image_gives_the_layout_of_its_manifest_entry`, `the_generated_images_are_synthetic`, and the CI step "conformance files (image directory)"

#### Scenario: Comparison
- **WHEN** the CI generates the folder again
- **THEN** a changed, missing or extra file fails the CI, and every new image also equals its H8 directory entry
