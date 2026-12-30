## MODIFIED Requirements

### Requirement: H5.4 No other operation
The plain read machine and the write machine SHALL return a pack error and send nothing. The model access SHALL report read as allowed exactly for first-family model texts and write as not allowed for every model.

Tests: `the_plain_read_machine_is_a_pack_error_and_the_prepared_one_builds`, `the_write_machine_is_a_pack_error`, `only_first_family_texts_have_the_read_allowance`, `the_status_gives_no_allowance`, `the_verified_models_of_the_pack_have_the_read_allowance_and_no_write_allowance`

#### Scenario: Other machines
- **WHEN** the DriverPack is asked for the plain read or the write machine
- **THEN** it returns a pack error

#### Scenario: Model access
- **WHEN** the model access of a verified, an unverified or an unlisted model is asked, and of each verified model of the pack's own declaration
- **THEN** write is not allowed, and read is allowed only for a model text of the first family; each verified model of the pack's declaration has the status verified, read allowed and write not allowed

### Requirement: H5.8 Model status
The status SHALL be verified, unverified or unknown. It SHALL come from the models list of the pack's version declaration by an exact compare, not from the family. The declaration lists `HP785-000G0000-MB00DC-Uv-0-G` and `HM785-000G000D-0B00DC-Uv-H-K` as verified; every other model is unknown. The identity queries SHALL need no opt-in.

Tests: `the_status_comes_from_the_models_list_by_an_exact_compare`, `the_pack_lists_two_models_as_verified_and_every_other_is_unknown`

#### Scenario: Synthetic models list
- **WHEN** a synthetic list has one verified and one unverified model
- **THEN** each gives its status, and an unlisted model or one that differs in one character or in case is unknown

#### Scenario: Own declaration
- **WHEN** the status of each of the two listed model texts is asked with the pack's own declaration
- **THEN** each is verified, and a synthetic model text, a family prefix or a changed form of a listed text is unknown
