## MODIFIED Requirements

### Requirement: H5.4 No other operation
The plain read machine and the write machine SHALL return a pack error and send nothing. The model access SHALL report read as allowed exactly for first-family model texts and write as not allowed for every model.

Tests: `the_plain_read_machine_is_a_pack_error_and_the_prepared_one_builds`, `the_write_machine_is_a_pack_error`, `only_first_family_texts_have_the_read_allowance`, `the_status_gives_no_allowance`

#### Scenario: Other machines
- **WHEN** the DriverPack is asked for the plain read or the write machine
- **THEN** it returns a pack error

#### Scenario: Model access
- **WHEN** the model access of a verified, an unverified or an unlisted model is asked
- **THEN** write is not allowed, and read is allowed only for a model text of the first family
