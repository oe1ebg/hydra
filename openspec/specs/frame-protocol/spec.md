# frame-protocol Specification

## Purpose

The two frame layers of the read path, the checks of every answer, and the rules of the link: packet numbers,
step timeouts and the block retry. The pack builds each request and accepts an answer only when every check
passes. It never repairs or guesses an answer, and no error holds payload bytes. The pack works on byte buffers
and sends nothing itself: every frame goes through the rigpack gate (capability `read-gate`).

Source kinds: "analysis of the vendor protocol" and "radio" (frames shown by a radio). A fact that one radio only
showed is marked unconfirmed. The timeouts and the retry are design values that the owner accepted.

## Requirements

### Requirement: H3.1 Outer packet
The pack SHALL build and parse the outer packet: a 12-byte header, then the inner frame. The connect request and its answer SHALL be 12 bytes with no inner frame. An answer SHALL be checked for start byte, version, block, source, destination and checksum. Outer opcodes 0x10, 0xFC, 0xFB and 0xFA in an answer SHALL be a stated error. Confirmed on two radios.

Tests: `the_request_transcripts_equal_the_built_requests`, `each_good_answer_is_accepted_and_each_bad_one_names_its_check`

#### Scenario: Block read request
- **WHEN** the block read request for address 4660 and length 256 is built
- **THEN** it is the 31 bytes of the independent generator's transcript, and the connect request is 12 bytes with version 0, opcode 0xFE, source 0x20, destination 0x10, number 0, length 12 and a correct checksum

#### Scenario: Bad outer field
- **WHEN** an answer has a wrong start byte, version, block, source, destination or checksum, or outer opcode 0x10, 0xFC, 0xFB or 0xFA
- **THEN** it is refused with an error that names that field

#### Scenario: Header layout
- **WHEN** a request is built
- **THEN** byte 0 is 0x7E, byte 1 the version (0 connect request, 1 other requests, 4 answers), byte 2 the block 0, byte 3 the opcode (0xFE connect, 0xFD connect accepted, 0x00 data), byte 4 the source (host 0x20, radio 0x10), byte 5 the destination, bytes 6-7 the packet number (big-endian, 0 in every request) and bytes 8-9 the total length (big-endian, header plus inner frame, 12 for connect)

#### Scenario: Outer checksum
- **WHEN** the checksum of a packet is computed
- **THEN** bytes 10-11 hold it little-endian: the sum of the little-endian 16-bit words of the packet with these bytes as zero, an odd last byte as the low byte of a word, the carries folded, the result inverted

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

### Requirement: H3.3 Answer assembly
An answer SHALL be assembled from IN transfers by the outer length until the step timeout. A transfer of 0 bytes SHALL be skipped. An outer length below 12 or above 1532 SHALL be refused at the header. In the pack's assembler, bytes after the frame SHALL be the error extra bytes and SHALL NOT be kept. The IN buffer size SHALL be 4096. Several frames are not established (unconfirmed).

Tests: the tests marked REQ-3 in `frame_protocol.rs` and `read_leave.rs`

#### Scenario: Split answer
- **WHEN** an answer comes in two IN transfers, or with a 0-byte transfer before or within it
- **THEN** the answer is accepted

#### Scenario: Bad length or extra bytes
- **WHEN** the pack's assembler gets an outer length of 11 or 1533, or one more byte or a second frame behind the answer
- **THEN** the answer is refused with a length error or the extra-bytes error

#### Scenario: Extra bytes in the kit's session
- **WHEN** one extra byte follows the enter, prepare, block or leave answer in the kit's prepared read
- **THEN** the kit gives no error, because it does not use the pack's assembler (a kit gap, H4.7): the read ends as good, and the image does not hold the extra byte

#### Scenario: Length-prefixed framing
- **WHEN** the declaration is read
- **THEN** the framing is the kit's length-prefixed one: offset 8, width 2, big-endian, value = frame length

#### Scenario: Buffer size
- **WHEN** the declaration is read
- **THEN** the IN buffer size is 4096

### Requirement: H3.4 Answer checks
An answer SHALL be accepted only when every check passes, in this order: outer, inner, opcode, status, exact length. The opcode is the answer opcode of the pending request. Every answer that is not a good form SHALL be a stated error that names the failed check. No answer SHALL be repaired or guessed.

Tests: the tests marked REQ-4 in `frame_protocol.rs`

#### Scenario: One failed check
- **WHEN** an answer fails exactly one check
- **THEN** the error names that check and no other

#### Scenario: Two failed checks
- **WHEN** an answer fails two checks
- **THEN** the error names the first one in the stated order

#### Scenario: Block echo
- **WHEN** a block answer has a wrong selector, address or length echo, or is one byte short or long
- **THEN** it is refused, and no corrected or partial answer is returned

#### Scenario: Index of a string answer
- **WHEN** a 0x8201 answer does not hold the index of the pending 0x0201 request in payload bytes 4 to 7 (32 bits little-endian), for example a late answer to another index
- **THEN** it is refused with the index error, and the request is not retried
- **AND** this holds for both product ids; source kind "radio": confirmed on two radios for 0x0A11, unconfirmed for 0x0A12 (one radio only)

#### Scenario: Good forms
- **WHEN** an answer is checked
- **THEN** the good forms are: connect answer with outer opcode 0xFD and 12 bytes; 0x8205 with 40 bytes and bytes 0-7 zero; 0x8203 with 72 bytes and status 0; 0x8201 with 72 bytes, status 0 and the index of the request; 0x81C5 with status 0, mode echo 0, a 16-bit little-endian n and n bytes, for any n that agrees with the inner length; 0x81D3 with 10 bytes, status 0 and mode 0; 0x81C7 with 13+len bytes, status 0 and the selector, address and length echoed; 0x81C6 with the byte 0x00

#### Scenario: Enter n
- **WHEN** the n of an enter answer disagrees with the inner length
- **THEN** it is refused, and n = 185 or another consistent n is accepted

### Requirement: H3.5 Error answers of the radio
Form 1 of an error answer is the normal answer opcode with payload byte 0 (status) not 0, with a payload of any size. Form 2 is opcode 0xF001 with an empty payload: not supported. The error SHALL name the step and the status. A status error or 0xF001 SHALL NOT be retried and no other request SHALL be tried in its place. A frame without a pending request SHALL be a stated error.

Tests: the tests marked REQ-5 in `frame_protocol.rs`

#### Scenario: Status error
- **WHEN** a short status-error answer arrives
- **THEN** the error names the step and the status, and the request is not retried

#### Scenario: Status error of full size
- **WHEN** a 0x8205, 0x8203 or 0x8201 answer has the size of a good answer and a status that is not 0
- **THEN** it is refused with the status error, which names the step and the status

#### Scenario: Not supported
- **WHEN** the answer has opcode 0xF001
- **THEN** the error says not supported and no further request follows except the leave step

#### Scenario: Password
- **WHEN** the enter answer has status 2 or 3
- **THEN** the pack's error says protected by a password and one enter frame was sent

#### Scenario: Error text in the kit's session
- **WHEN** the pack refuses an answer in the kit's session
- **THEN** the kit shows only its own kind of error and the step; the password text and the status of the pack's error do not reach the user, because the kit's hook error carries no text (a kit gap, H4.7)

#### Scenario: Unrequested frame
- **WHEN** a frame arrives with no request pending
- **THEN** it is refused with the unrequested-frame error

### Requirement: H3.6 Packet numbers
Every request SHALL carry packet number 0. With L the last accepted number (0 after a connect) and S the number of data requests sent since, a data answer SHALL be accepted only if L < N <= L+S. A number lower than or equal to L SHALL be the error repeated or earlier answer, a higher one a packet-number error. A wrap past 0xFFFF SHALL be refused.

Tests: `packet_numbers_follow_the_window`, `an_accepted_answer_starts_the_window_again`, `a_wrap_past_0xffff_is_refused`

#### Scenario: Numbers in sequence
- **WHEN** answers numbered 1, 2, 3 follow a connect
- **THEN** they are accepted, also after a block retry with a gap within the window

#### Scenario: Bad numbers
- **WHEN** an answer is repeated, earlier, above L+S or needs a wrap past 0xFFFF
- **THEN** it is refused with the error of its kind

#### Scenario: Connect and leave answers
- **WHEN** a connect or leave answer has any packet number
- **THEN** the number is not checked

### Requirement: H3.7 Lengths before use
Every length from the radio (outer length, inner length, the n of the enter answer, the data length of a block answer) SHALL be checked against the bytes that arrived before it is used as an index or a size. Parsing arbitrary or cut bytes SHALL NOT panic.

Tests: `a_length_larger_than_the_bytes_is_a_length_error_and_nothing_panics`

#### Scenario: Long length field
- **WHEN** a length field is larger than the bytes that arrived
- **THEN** the result is a stated length error

#### Scenario: Random and cut bytes
- **WHEN** random byte strings and every prefix of a good answer are parsed
- **THEN** no panic occurs

### Requirement: H3.8 Step timeouts and block retry
Each step SHALL declare its timeout: connect, each identity query, enter, block read and leave 3000 ms, prepare 30000 ms. The block retry SHALL be limit 2, pause 50 ms, window 50 ms, and the prepared read SHALL declare connect_step and discard_ms 50. These are design values (unconfirmed). A missing answer SHALL be a timeout error that names its step.

Tests: `each_step_has_its_timeout`, `the_declaration_has_the_connect_step_and_the_discard_window`

#### Scenario: Declared values
- **WHEN** the declaration is read
- **THEN** each step has the timeout above, block_retry is limit 2, pause_ms 50, window_ms 50, and the prepared read has connect_step connect and discard_ms 50

#### Scenario: Silent radio
- **WHEN** the fake radio is silent at a step
- **THEN** the run ends with a timeout error that names that step

### Requirement: H3.9 Errors without payload
Errors and log lines SHALL name the step and the check. They SHALL NOT contain payload bytes or text decoded from a payload: the enter answer holds the serial number and the block answers hold the codeplug. The debug text of the assembler SHALL give the number of buffered bytes and SHALL NOT give the bytes.

Tests: `errors_name_the_step_and_the_check_and_hold_no_payload`, `the_debug_text_of_the_assembler_holds_the_length_and_no_byte`

#### Scenario: Failure text
- **WHEN** a check fails on an answer with a payload
- **THEN** the display and debug text of the error name the step and the check and hold no payload byte, in hex or as text

#### Scenario: Debug text of a part of an answer
- **WHEN** the assembler holds a part of an enter answer and its debug text is made
- **THEN** the text gives the number of buffered bytes and the step, and holds no byte of the answer

### Requirement: H3.10 Synthetic test data
A fake radio without I/O SHALL answer the read path and SHALL be able to fail in each way of the scenario. The transcripts SHALL come from a generator that is independent of the pack code and computes both checksums itself. The project checks SHALL regenerate them and compare them with the tracked files. No test SHALL use a capture or talk to a radio.

Tests: `the_fake_radio_answers_the_read_path_and_each_failure_mode_has_a_test`, `each_failure_mode_of_the_fake_radio_ends_as_stated`

#### Scenario: Transcripts
- **WHEN** `tools/ci.sh` runs
- **THEN** the generator rebuilds the tracked transcripts byte for byte

#### Scenario: Failure modes
- **WHEN** the fake radio is told to fail
- **THEN** each failure mode is used by at least one test

#### Scenario: Failure modes
- **WHEN** the fake radio is told to fail
- **THEN** it can give: no answer, late answer, wrong packet number, wrong opcode, each checksum wrong, cut answer, too long length, status error (also short), 0xF001, answer in two transfers, 0-byte transfer, extra bytes, late answer before the leave answer, lost enter answer, retry with a number gap, disconnect
