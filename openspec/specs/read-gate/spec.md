# read-gate Specification

## Purpose

The read allowlist and the gate for the read path. Every frame goes through the rigpack gate, which admits only
the approved entries, each pinned over the whole envelope. A named session bound limits the block read. Deny
entries with reasons are a second barrier behind the allowlist. The write set stays empty and no option opens the
write path (safety rules S1, S2 and S5). The leave step is declared with the kit's `prepared_read` members.

Source kind of the entries: "radio" (confirmed on two radios for product id 0x0A11, on one radio for 0x0A12). The
owner approved the entries by name.

## Requirements

### Requirement: H4.1 Read allowlist, product id 0x0A11
For product id 0x0A11 the allowlist SHALL hold exactly the ten entries of the scenario and nothing else. 0x0A66 and 0x0201 with index 18 stay out. Every other frame SHALL be refused before the transport.

Tests: `the_allowlist_holds_exactly_the_ten_entries_and_each_frame_is_admitted`, `only_the_allowlisted_opcodes_pass_a_sweep_of_every_inner_opcode`

#### Scenario: The entries
- **WHEN** the allowlist is read
- **THEN** it holds the ten entries above and each generated frame is admitted

#### Scenario: Refused frame
- **WHEN** a frame outside the entries is sent
- **THEN** the gate refuses it and the fake USB records no OUT transfer

#### Scenario: Entry list
- **WHEN** the allowlist is read
- **THEN** it holds: connect (12 bytes); 0x0205 with payload 00; 0x0203 with payload 00; 0x0201 with payload 00, 04 and 09 (one entry each); 0x01C5 with 17 zero bytes; 0x01D3 with 9 zero bytes; 0x01C7 with 12 bytes (selector 00 00 00 01 00 00, address 32 bits little-endian, length 16 bits little-endian, 1 to 1500); 0x01C6 with payload 00

### Requirement: H4.2 Narrow entries over the whole envelope
Each entry SHALL pin the outer header, the exact frame size equal to the outer length, the inner type, opcode and length, each fixed payload byte, the end byte and both checksums. Nothing SHALL follow the end byte. No entry SHALL admit an opcode with a free payload. A pack refinement SHALL check both checksums (the kit has no such kind, oe1ebg/rigpack#473) and only narrows.

Tests: `a_changed_byte_a_wrong_checksum_or_trailing_bytes_are_refused`

#### Scenario: Changed frame
- **WHEN** a frame differs from an entry in one fixed byte, a header byte, a length field or either checksum
- **THEN** it is refused

#### Scenario: Extra bytes
- **WHEN** a frame has one extra byte or a second frame behind it
- **THEN** it is refused

### Requirement: H4.3 Block-read bound
The block read entry SHALL be limited by a named session bound: address + length, without wrap-around, SHALL be at most the stream length of the prepare answer. Length 0 SHALL be refused. The prepare answer SHALL be accepted only with 0 < stream length <= 16 MiB and 0 < image size <= 64 MiB (sanity limits, unconfirmed). Connect and identity frames SHALL name no bound.

Tests: `the_block_read_is_bound_by_the_session`, `the_prepare_answer_must_be_within_the_bounds`

#### Scenario: Bound
- **WHEN** a block read ends on the bound, or one byte after it
- **THEN** the first is admitted and the second is refused

#### Scenario: Length and wrap
- **WHEN** a block read has length 0 or 1501, or address + length would wrap
- **THEN** it is refused

#### Scenario: Empty session
- **WHEN** connect and identity frames are checked with an empty session
- **THEN** they are admitted

### Requirement: H4.4 Deny entries
The pack SHALL declare deny entries, each with its reason, as a second barrier behind the allowlist. Deny entries on 0x01C5, 0x01D3 and 0x01C7 SHALL match only the forms that the allowlist does not admit. A frame that no list names SHALL be refused too.

Tests: `each_deny_entry_refuses_a_frame_and_names_its_reason`, `no_deny_entry_matches_an_allowlisted_frame_and_unlisted_opcodes_are_refused`

#### Scenario: Deny entry
- **WHEN** a frame of a deny entry is sent
- **THEN** it is refused and the refusal names that entry's reason

#### Scenario: Allowlisted frame
- **WHEN** an allowlisted frame is checked against the deny entries
- **THEN** no deny entry matches it, and no admitted 0x01C5 frame has a mode other than 0

#### Scenario: Unlisted opcode
- **WHEN** a frame has an opcode that no list names
- **THEN** it is refused

#### Scenario: Entry list
- **WHEN** the deny entries are read
- **THEN** they hold: an outer opcode other than 0xFE and 0x00; an inner type other than 0x02; an inner opcode of 0x8000 and above; bytes without the start byte; 0x01C5 with modes 1 to 255 (each with its reason) and mode 0 with a password byte not 0; 0x01D3 with any byte not 0; 0x01C7 with another selector or a 10-byte payload; the write, flash, mode, settings, clock, host-data, licence, reset, firmware-loader, transmit, disable and key opcodes; the control queries that are not needed; and the opcodes that are known but not understood

### Requirement: H4.5 No write path and no bypass
The write set SHALL stay empty and the pack SHALL declare no opt-in that opens the write path. The pack SHALL add no way to send a frame around the gate and no run-time option that changes a gate rule.

Tests: `no_run_time_option_and_no_write_path_exist`, `the_pack_source_makes_no_transfer_of_its_own`

#### Scenario: Declaration and source
- **WHEN** the declaration and the source of the pack are read
- **THEN** the write set is empty or absent, there is no write opt-in, the source scan finds no USB transfer of the pack's own, and no function, option or environment variable changes an allowlist, deny or bound rule

### Requirement: H4.6 Product id 0x0A12
For product id 0x0A12 the allowlist SHALL hold only: connect, 0x0205 with payload 00, 0x0203 with payload 00, and 0x0201 with payload 00, 04 and 09 (confirmed on one radio only: unconfirmed). No read-mode entry (enter, prepare, block read, leave) SHALL apply to it. A device that usb-discovery refuses SHALL still get no frame.

Tests: `the_second_platform_gets_its_six_frames_and_no_read_mode`, `an_unlisted_device_and_the_loader_device_get_no_frame`

#### Scenario: Six frames
- **WHEN** the pack's gate check gets the frames of the read path for product id 0x0A12
- **THEN** it admits the six frames and refuses the enter, prepare, block read and leave frames

#### Scenario: Product id in the kit's identify step
- **WHEN** a machine of the kit's identify step, whose gate has an empty session with no target, gives an enter, prepare or leave frame to a 0x0A12 device
- **THEN** the kit's gate admits it, because a gate without a target ignores the targets of an entry (a kit gap, H4.7); a block read is refused, because the session has no bound, and a frame outside the ten entries is refused
- **AND** the declared identify sequence holds only connect and the identity queries, so it gives no such frame

#### Scenario: Refused devices
- **WHEN** a device refused by H2.3 or H2.4 is present
- **THEN** it gets no frame and the fake USB records no OUT transfer

### Requirement: H4.7 Leaving the read mode
The pack SHALL declare enter, leave and block retry with the kit's `prepared_read` members and SHALL add no session code of its own. The leave frame SHALL be sent once after the last block, and once after a failure, a timeout, a refused frame or an interrupt, if the enter frame was sent. After a disconnect there SHALL be one leave attempt at most and no reconnect.

Tests: `the_read_is_declared_with_the_kits_prepared_read_members`, and the tests of `read_leave.rs`

#### Scenario: Declaration
- **WHEN** the declaration is read
- **THEN** it names enter, leave and block_retry as prepared_read members and the proto module has no session loop

#### Scenario: Leave after failure
- **WHEN** the fake radio fails at a step after a good enter answer
- **THEN** it counts exactly one leave frame, and before the enter frame none

#### Scenario: Leave answers
- **WHEN** the leave step runs
- **THEN** a good 0x81C6 that comes alone is accepted, and a leave failure is attached to the first error and does not replace it

#### Scenario: Late answer before the leave answer
- **WHEN** a late answer comes before the good 0x81C6
- **THEN** the late answer is not skipped: after a failure the kit joins both and reports the leave as unanswered, and after a complete read the read fails with an unexpected answer at the leave step and gives no image
- **AND** the leave frame is sent once in both cases

#### Scenario: Lost enter answer
- **WHEN** the enter answer is lost
- **THEN** the kit ends the session with its own timeout error, without the hint to switch the radio off and on, because the pack cannot attach a hint to a lost answer; this is reported and not worked around
- **AND** the pack's own error for a bad enter answer carries the hint, but the kit's hook error carries no text, so the kit's session does not show the hint

#### Scenario: Kit gaps
- **WHEN** the designs of this capability are read
- **THEN** they record, as not worked around: no leave when the enter answer is lost or bad; no connect step before enter in the prepared read; no discard of stale bytes at open; no product id in the gate of the identify step; a late answer joined with the leave answer; extra bytes not refused; no text in the hook error, so the password text, the status and the hint do not reach the user

#### Scenario: Condition of a live read
- **WHEN** a change adds a live read or a driver pack
- **THEN** that change settles each of these gaps, in the kit or in the pack, before the first frame goes to a radio
- **AND** the identify run settles them for itself only (scenario "Kit gaps in the identify run"), so every gap stays open for the codeplug read

#### Scenario: Kit gaps in the identify run
- **WHEN** the identify run of capability `radio-identity` is read against the gaps above
- **THEN** no enter frame is sent, so a leave after a lost enter answer, a missing connect before enter and a late answer joined with the leave answer cannot occur
- **AND** the gate of the identify step has no product id, but the machine is fixed, all six frames are approved for both product ids, the DriverPack is private and H2.3 refuses other devices
- **AND** stale bytes at open end the run with no identity (the checks of the kit), and the pack's assembler refuses extra bytes
- **AND** the error names the step and the kit's reason and shows no status number; the missing text in the kit's hook error is reported and not worked around

### Requirement: H4.8 Gate sweeps
With correct checksums, only allowlisted frames SHALL pass the gate in each sweep of the scenario.

Tests: `only_the_allowlisted_opcodes_pass_a_sweep_of_every_inner_opcode`, `only_the_right_outer_opcode_and_inner_type_pass`

#### Scenario: Sweeps
- **WHEN** each sweep runs
- **THEN** exactly the allowlisted frames are admitted and every other frame is refused before the transport

#### Scenario: Sweep list
- **WHEN** the sweeps run
- **THEN** they cover: every inner opcode value 0x0000 to 0xFFFF, every outer opcode value, every inner type value, every mode of 0x01C5, each byte of 0x01D3 set non-zero, each selector byte of 0x01C7 changed, and each allowed frame with one byte or a second frame behind it
