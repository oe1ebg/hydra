## MODIFIED Requirements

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
