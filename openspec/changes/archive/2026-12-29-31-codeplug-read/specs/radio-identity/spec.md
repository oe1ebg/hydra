## MODIFIED Requirements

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

Tests: `the_plain_read_machine_is_a_pack_error_and_the_prepared_one_is_built`, `the_write_machine_is_a_pack_error`, `only_a_first_family_text_has_the_read_allowance_and_no_model_the_write_allowance`, `a_verified_model_has_no_write_allowance`

#### Scenario: Other machines
- **WHEN** the DriverPack is asked for the plain read or the write machine
- **THEN** it returns a pack error

#### Scenario: Model access
- **WHEN** the model access of a verified, an unverified or an unlisted model is asked
- **THEN** write is not allowed, and read is allowed only for a model text of the first family
