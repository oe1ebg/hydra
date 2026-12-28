## MODIFIED Requirements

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
Bytes of a record that no declared field explains SHALL be kept without loss and reported as unknown bytes through the kit's unknown-bytes support. The pack SHALL NOT add its own copy of a kit layer. Unused bits of a partly decoded byte SHALL be kept as unknown. The declared fields and the unknown bytes of a record together SHALL give back every byte of the record. The meaning of the fields is in H10.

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
