## MODIFIED Requirements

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
