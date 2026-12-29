# radio-identity Specification

## Purpose

The identify run of the pack: which radio answers, before any read mode. The pack supplies the identify machine to
the kit's driver, which runs the session, the gate and the transport. The result holds the model text, the firmware
(not known in this change), the family and the model status. Every other value of an identity answer is private: it
is checked and dropped. The run sends only frames of the read allowlist and needs no opt-in (safety rules S1 to S5).

Source kinds: "radio" (the family prefixes, confirmed on real radios), "analysis of the vendor protocol", and
"generator" and "radio" for the form of the model text, which is unconfirmed: its real sources are two radios, one of
each listed model. The meaning of the string and block answers is open. Two model texts are listed as verified and
every other is unknown; no model has a write allowance.

## Requirements

### Requirement: H5.1 Identify frames
The identify run SHALL send connect, query_block, query_model and query_string with index 00, 04 and 09, in this order. Each frame SHALL be the allowlisted frame of its step and SHALL be sent once. The run SHALL send nothing else. The allowlist, the deny entries, the write set and the protocol declaration SHALL NOT change.

Tests: `the_identify_run_sends_exactly_the_six_allowlisted_frames`, `the_builders_of_the_pack_give_the_same_six_frames`, `the_write_set_stays_empty_and_the_run_has_no_option`

#### Scenario: Six frames for both product ids
- **WHEN** the identify run goes against the fake radio for product id 0x0A11 and for 0x0A12
- **THEN** the fake USB records exactly the six allowlisted frames in the order above, and the gate admits each of them

#### Scenario: Allowlist unchanged
- **WHEN** the allowlist is counted
- **THEN** it holds ten entries for 0x0A11 and six for 0x0A12

### Requirement: H5.2 Answers
Every answer SHALL go through the pack's assembler and answer checker. The first failure SHALL end the run with an error that names the step. The run SHALL NOT retry and SHALL NOT return a partial identity.

Tests: `every_failure_ends_the_run_at_its_step_with_no_identity_and_no_later_frame`, `an_answer_with_extra_bytes_ends_the_run_with_no_identity`, `a_stale_answer_at_open_ends_the_run_with_no_identity`

#### Scenario: Failure at a step
- **WHEN** the fake radio fails in one of the modes at connect, query_block, query_model or query_string
- **THEN** the run returns an error that names that step, returns no identity and sends no frame after the frame of the failing step

#### Scenario: Stale and extra bytes
- **WHEN** an answer is already in the buffer when the device opens, or an answer has extra bytes
- **THEN** the run ends with an error and gives no identity

### Requirement: H5.3 Kit driver
The pack SHALL implement the kit's DriverPack on its private gate type and supply the identify machine and the prepared read machine. The kit's driver SHALL run the session, the gate and the transport. The pack SHALL expose one public identify function and one public read function, and no public DriverPack type.

Tests: `no_public_item_names_the_driver_pack_or_the_gate_type`, `the_proto_module_has_no_session_loop_of_its_own`

#### Scenario: Public functions
- **WHEN** the public items of the pack are read
- **THEN** none of them names the DriverPack type or the gate type, and the identify function runs against the fake USB

#### Scenario: No session code in the proto module
- **WHEN** the source of the proto module is scanned
- **THEN** it holds no own transfer, sleep, clock read, opener or environment access

### Requirement: H5.4 No other operation
The plain read machine and the write machine SHALL return a pack error and send nothing. The model access SHALL report read as allowed exactly for first-family model texts and write as not allowed for every model.

Tests: `the_plain_read_machine_is_a_pack_error_and_the_prepared_one_builds`, `the_write_machine_is_a_pack_error`, `only_first_family_texts_have_the_read_allowance`, `the_status_gives_no_allowance`, `the_verified_models_of_the_pack_have_the_read_allowance_and_no_write_allowance`

#### Scenario: Other machines
- **WHEN** the DriverPack is asked for the plain read or the write machine
- **THEN** it returns a pack error

#### Scenario: Model access
- **WHEN** the model access of a verified, an unverified or an unlisted model is asked, and of each verified model of the pack's own declaration
- **THEN** write is not allowed, and read is allowed only for a model text of the first family; each verified model of the pack's declaration has the status verified, read allowed and write not allowed

### Requirement: H5.5 Result
The result SHALL hold only the model text, the firmware text or not known, the family and the model status. The machine SHALL give the kit's identity with size 0 and an empty firmware text, which means not known. The firmware SHALL always be not known in this change.

Tests: `a_good_run_returns_exactly_the_four_values`, `string_answers_never_give_a_firmware_and_never_end_the_run`, `a_bad_firmware_text_is_not_known`, `a_good_run_gives_an_identity_of_size_0_with_an_empty_firmware`

#### Scenario: Good run
- **WHEN** a good synthetic run ends
- **THEN** the result has exactly the four fields, the firmware is not known and the identity of the machine has size 0 and an empty firmware text

#### Scenario: Bad firmware text
- **WHEN** the firmware text of an identity is empty or is not printable ASCII
- **THEN** the firmware is not known, and the run does not end

### Requirement: H5.6 Model text
The model text SHALL be read from the query_model answer payload as UTF-16LE from offset 8, up to the first zero code unit or the end of the 72 bytes. The form (source kinds generator and radio) is unconfirmed. A text that is empty, undecodable or not printable ASCII SHALL end the run with an unexpected-answer error at query_model.

Tests: `a_bad_model_text_ends_the_run_at_query_model_with_an_unexpected_answer`, `a_good_model_text_is_returned_exactly`, `the_text_ends_at_the_first_zero_unit`

#### Scenario: Bad text
- **WHEN** the model text is empty, holds an unpaired surrogate, a control character or another character outside printable ASCII
- **THEN** the run ends with an unexpected-answer error that names query_model and gives no identity

#### Scenario: Good text
- **WHEN** the model text is good
- **THEN** it is returned exactly

#### Scenario: Damaged string answers
- **WHEN** a string answer holds an empty, damaged or control-character text
- **THEN** the run still gives an identity with the firmware not known

### Requirement: H5.7 Family
Patterns declared in the pack SHALL decide the family before any read mode, over the model text or the firmware text only. The family SHALL be the first family when a first-family pattern matches and none with another verdict matches, and not known otherwise. The product id and the user SHALL NOT set it.

Tests: `the_family_follows_the_patterns_and_nothing_else`, `the_declared_patterns_decide_the_first_family_by_its_two_prefixes`, `the_product_id_does_not_change_the_family`

#### Scenario: Synthetic list
- **WHEN** a synthetic list decides a matching text, a non-matching text and a text that matches contradicting patterns
- **THEN** the family is first, not known and not known

#### Scenario: Declared list
- **WHEN** a synthetic text starts with a declared prefix, and another text does not
- **THEN** the first gives the first family and the other gives not known, for product id 0x0A11 and for 0x0A12 alike

### Requirement: H5.8 Model status
The status SHALL be verified, unverified or unknown. It SHALL come from the models list of the pack's version declaration by an exact compare, not from the family. The declaration lists `HP785-000G0000-MB00DC-Uv-0-G` and `HM785-000G000D-0B00DC-Uv-H-K` as verified; every other model is unknown. The identity queries SHALL need no opt-in.

Tests: `the_status_comes_from_the_models_list_by_an_exact_compare`, `the_pack_lists_two_models_as_verified_and_every_other_is_unknown`

#### Scenario: Synthetic models list
- **WHEN** a synthetic list has one verified and one unverified model
- **THEN** each gives its status, and an unlisted model or one that differs in one character or in case is unknown

#### Scenario: Own declaration
- **WHEN** the status of each of the two listed model texts is asked with the pack's own declaration
- **THEN** each is verified, and a synthetic model text, a family prefix or a changed form of a listed text is unknown

### Requirement: H5.9 Private values
Every value of an identity answer other than the model and the firmware SHALL be private: the whole query_block answer, every query_string answer and the model answer outside the model text. The machine SHALL drop them. They SHALL NOT reach a result, output, error, log or debug text, not even as a hash.

Tests: `no_private_value_reaches_a_result_an_error_or_a_debug_text`, `no_private_value_reaches_the_program_output`

#### Scenario: Planted values
- **WHEN** the fake radio plants distinct markers in every private value and the run ends well or with a failure
- **THEN** no marker is found in the result, the error, their debug texts or the program output, as text, as hex in both cases or as base64
