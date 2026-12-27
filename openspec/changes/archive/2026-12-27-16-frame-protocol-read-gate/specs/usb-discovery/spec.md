## MODIFIED Requirements

### Requirement: H2.7 No frame
This capability SHALL NOT add a way to send a frame (safety rule S1), SHALL make no USB transfer of its own and SHALL add no allowlist entry of its own. The write set stays empty and the read allowlist holds exactly the approved entries of `read-gate`. Every later frame SHALL go through the rigpack gate.

Tests: `the_pack_source_makes_no_transfer_of_its_own`, `the_write_set_is_empty_and_the_allowlist_holds_the_approved_entries`

#### Scenario: No transfer
- **WHEN** any session of this capability opens or is refused
- **THEN** the fake USB records no OUT transfer

#### Scenario: Pinned allowlist
- **WHEN** an allowlist entry is added or removed, or the write set gains an entry
- **THEN** the replacing test fails
