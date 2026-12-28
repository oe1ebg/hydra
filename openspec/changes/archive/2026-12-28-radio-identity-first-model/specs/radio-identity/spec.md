## MODIFIED Requirements

### Requirement: H5.6 Model text
The model text SHALL be read from the query_model answer payload as UTF-16LE from offset 8, up to the first zero code unit or the end of the 72 bytes. The form is unconfirmed. A text that is empty, does not decode or is not printable ASCII SHALL end the run with an unexpected-answer error at query_model.

Tests: `a_bad_model_text_ends_the_run_at_query_model_with_an_unexpected_answer`, `a_good_model_text_is_returned_exactly`, `the_text_ends_at_the_first_zero_unit`

#### Scenario: Source of the form
- **WHEN** the source of the form of the model text is asked
- **THEN** the source kinds are generator and radio, and the form stays unconfirmed because only one radio has shown it

#### Scenario: Bad text
- **WHEN** the model text is empty, holds an unpaired surrogate, a control character or another character outside printable ASCII
- **THEN** the run ends with an unexpected-answer error that names query_model and gives no identity

#### Scenario: Good text
- **WHEN** the model text is good
- **THEN** it is returned exactly

#### Scenario: Damaged string answers
- **WHEN** a string answer holds an empty, damaged or control-character text
- **THEN** the run still gives an identity with the firmware not known

### Requirement: H5.8 Model status
The status SHALL be verified, unverified or unknown. It SHALL come from the models list of the pack's version declaration by an exact compare and SHALL NOT depend on the family. The declaration lists exactly one model, `HP785-000G0000-MB00DC-Uv-0-G`, as unverified, and every other model is unknown. The identity queries SHALL need no opt-in.

Tests: `the_status_comes_from_the_models_list_by_an_exact_compare`, `the_pack_lists_one_model_as_unverified_and_every_other_is_unknown`

#### Scenario: Synthetic models list
- **WHEN** a synthetic list has one verified and one unverified model
- **THEN** each gives its status, and an unlisted model or one that differs in one character or in case is unknown

#### Scenario: Own declaration
- **WHEN** the status of the listed model text is asked with the pack's own declaration
- **THEN** it is unverified, and a synthetic model text, a family prefix or a changed form of the listed text is unknown
