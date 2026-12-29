## MODIFIED Requirements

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
