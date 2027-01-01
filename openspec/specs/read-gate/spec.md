# read-gate Specification

## Purpose

The read allowlist and the gate for the read path. Every frame goes through the rigpack gate, which admits only
the approved entries, each pinned over the whole envelope. A named session bound limits the block read. Deny
entries with reasons are a second barrier behind the allowlist. The write set stays empty and no option opens the
write path (safety rules S1, S2 and S5). The leave step is declared with the kit's `prepared_read` members.

Source kind of the read allowlist entries: "radio" (confirmed on two radios for product id 0x0A11, on one radio for
0x0A12). The owner approved the entries by name. The source kinds of a deny entry support at least a part of it. Its
description says what is a rule of hydra, a precaution or not confirmed.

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

#### Scenario: Static bound
- **WHEN** the read session starts
- **THEN** it holds the bound `stream_length` at the declared maximum, 16 MiB, and the hook names it, so that the kit narrows it to the announced stream length

#### Scenario: No static bound
- **WHEN** a block read is checked in a session without the bound
- **THEN** it is refused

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

Tests: `the_second_platform_gets_its_six_frames_and_no_read_mode`, `a_device_of_another_product_id_is_not_opened_for_the_read`

#### Scenario: Six frames
- **WHEN** the pack's gate check gets the frames of the read path for product id 0x0A12
- **THEN** it admits the six frames and refuses the enter, prepare, block read and leave frames

#### Scenario: Read refused at the open
- **WHEN** the read runs against a device with product id 0x0A12
- **THEN** the pack's opener, not the kit gate, refuses it before any frame of the read open, because the kit gate does not check the product id of the open device (capability `codeplug-read`, H6.3)

#### Scenario: Refused devices
- **WHEN** a device refused by H2.3 or H2.4 is present
- **THEN** it gets no frame and the fake USB records no OUT transfer

#### Scenario: Gate of the identify step
- **WHEN** a gate with an empty session and no target checks the frames of the read path
- **THEN** it admits the enter, prepare and leave frames for product id 0x0A12, refuses a block read and every frame outside the ten entries, and only the fixed identify machine keeps these frames away: the declared identify sequence sends none of them

Tests of this scenario: `the_gate_of_the_identify_step_has_no_target_and_only_the_fixed_machine_keeps_the_read_frames_away`

### Requirement: H4.7 Leaving the read mode
The pack SHALL declare connect, enter, leave and block retry as `prepared_read` members. After the enter frame, the leave frame SHALL be sent once after the last block, and once after a failure, timeout, refusal or interrupt. After a disconnect there SHALL be one leave attempt at most, and no reconnect.

Tests: `a_failure_at_each_step_sends_one_leave_frame_after_the_enter_frame`, `a_leave_failure_does_not_replace_the_first_error`, `a_late_answer_before_the_leave_answer_fails_a_complete_read`

#### Scenario: Declaration
- **WHEN** the declaration is read
- **THEN** it names connect, enter, leave and block_retry as prepared_read members and the proto module has no session loop

#### Scenario: Leave after failure
- **WHEN** the fake radio fails at a step after the enter frame
- **THEN** it counts exactly one leave frame, and before the enter frame none

#### Scenario: Declaration and leave tests
- **WHEN** the leave tests of the pack run against the machine and the fake radio
- **THEN** a good read leaves once, a failure past the enter frame asks for one leave frame, a lost or failed enter answer asks for one leave frame, and after a disconnect one attempt gets no answer

Tests of this scenario: `the_read_is_declared_with_the_kits_prepared_read_members`, `a_good_read_returns_the_stream_and_leaves_once`, `after_a_failure_past_the_enter_the_machine_asks_for_one_leave`, `a_failed_or_lost_enter_asks_for_one_leave`, `a_disconnect_ends_the_run_and_the_leave_attempt_gets_no_answer`

#### Scenario: Leave failure
- **WHEN** a step fails after the enter frame and the leave frame gets no answer
- **THEN** the error of the step stays the first error, the leave failure is attached to it and does not replace it, and one leave frame is sent

Tests of this scenario: `a_leave_failure_does_not_replace_the_first_error`

#### Scenario: Late answer before the leave answer
- **WHEN** a late answer comes before the leave answer, after a failure or after a complete read
- **THEN** the read fails and gives no image, and exactly one leave frame is sent

Tests of this scenario: `a_late_answer_after_a_failure_hides_the_good_leave_answer`, `a_late_answer_before_the_leave_answer_fails_a_complete_read`, `a_late_answer_before_the_leave_answer_fails_the_read_with_one_leave_frame`

#### Scenario: Panic
- **WHEN** a panic ends the program after the enter frame
- **THEN** the kit sends no leave frame (a known limit of the kit, not worked around here), so the advice is to switch the radio off and on

#### Scenario: Gaps of the kit
- **WHEN** the read of the codeplug runs
- **THEN** no leave after a bad enter answer is settled by the kit's leave and the enter hook; no connect before enter and stale bytes are settled by the connect step and the discard window; no product id in the gate is settled by the pack's opener (H4.6); a late answer before the leave answer, extra bytes, and no text in the hook error are accepted and recorded in the design of the change that added the read

#### Scenario: Kit gaps in the identify run
- **WHEN** the identify run of capability `radio-identity` is read against the gaps above
- **THEN** no enter frame is sent, so a leave after a lost enter answer, a missing connect before enter and a late answer joined with the leave answer cannot occur
- **AND** the gate of the identify step has no product id, but the machine is fixed, all six frames are approved for both product ids, the DriverPack is private and H2.3 refuses other devices
- **AND** stale bytes at open end the run with no identity (the checks of the kit), and the pack's assembler refuses extra bytes

### Requirement: H4.8 Gate sweeps
With correct checksums, only allowlisted frames SHALL pass the gate in each sweep of the scenario.

Tests: `only_the_allowlisted_opcodes_pass_a_sweep_of_every_inner_opcode`, `only_the_right_outer_opcode_and_inner_type_pass`

#### Scenario: Sweeps
- **WHEN** each sweep runs
- **THEN** exactly the allowlisted frames are admitted and every other frame is refused before the transport

#### Scenario: Sweep list
- **WHEN** the sweeps run
- **THEN** they cover: every inner opcode value 0x0000 to 0xFFFF, every outer opcode value, every inner type value, every mode of 0x01C5, each byte of 0x01D3 set non-zero, each selector byte of 0x01C7 changed, and each allowed frame with one byte or a second frame behind it
