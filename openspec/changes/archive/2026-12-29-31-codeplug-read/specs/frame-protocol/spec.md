## MODIFIED Requirements

### Requirement: H3.2 Inner frame
The inner frame SHALL have n+7 bytes: type byte 0x02, opcode, payload length n, payload, checksum byte and end byte 0x03. The answer opcode SHALL be the request opcode OR 0x8000. The declaration SHALL hold the real framings, steps and sequences at the kit's schema 1.3.0, and no placeholder. Confirmed on real radios.

Tests: `each_good_answer_is_accepted_and_each_bad_one_names_its_check`, `the_placeholders_are_gone_and_the_declaration_loads`

#### Scenario: Inner checks
- **WHEN** an answer has a wrong type byte, end byte, inner length or inner checksum
- **THEN** it is refused with an error that names that check

#### Scenario: Declaration
- **WHEN** the pack's spec is loaded through the kit loader
- **THEN** it loads with schema 1.3.0, and no placeholder framing, step or sequence is left

#### Scenario: Inner layout
- **WHEN** an inner frame is built
- **THEN** the opcode and the length are 16 bits little-endian, the payload is at offset 5, the checksum byte at 5+n is the bitwise NOT of the 8-bit sum of the opcode, length and payload bytes plus 0x33 modulo 256, and the end byte is at 6+n

### Requirement: H3.8 Step timeouts and block retry
Each step SHALL declare its timeout: connect, each identity query, enter, block read and leave 3000 ms, prepare 30000 ms. The block retry SHALL be limit 2, pause 50 ms, window 50 ms, and the prepared read SHALL declare connect_step and discard_ms 50. These are design values (unconfirmed). A missing answer SHALL be a timeout error that names its step.

Tests: `each_step_has_its_timeout`, `the_declaration_has_the_connect_step_and_the_discard_window`

#### Scenario: Declared values
- **WHEN** the declaration is read
- **THEN** each step has the timeout above, block_retry is limit 2, pause_ms 50, window_ms 50, and the prepared read has connect_step connect and discard_ms 50

#### Scenario: Silent radio
- **WHEN** the fake radio is silent at a step
- **THEN** the run ends with a timeout error that names that step
