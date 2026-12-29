## MODIFIED Requirements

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
