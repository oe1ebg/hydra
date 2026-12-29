## MODIFIED Requirements

### Requirement: H6.2 Untested model
A model with the status unverified or unknown SHALL be read only with the flag `--allow-untested-model`. The pack's public read function SHALL enforce this. A model with the status verified SHALL be read without the flag. The flag SHALL NOT be stored and SHALL have no effect on a family that is not known.

Tests: `the_status_and_the_family_decide_before_the_read`, `the_verified_model_is_read_without_the_flag_and_a_changed_text_is_not`

#### Scenario: Verified model
- **WHEN** the model is the verified model of the pack's declaration and the flag is not given
- **THEN** the read completes, gives the image, and the identity has the status verified

#### Scenario: Without the flag
- **WHEN** the model is unverified or unknown and the flag is not given
- **THEN** the run ends after the identify with an error that names the model, its status and the flag, and a second run without the flag is refused again

#### Scenario: With the flag
- **WHEN** the flag is given
- **THEN** the read completes
