## MODIFIED Requirements

### Requirement: H13.19 Command radio-read
The program SHALL add `radio-read` as a kit extension with OUT, `--allow-untested-model`, `--keep-packed` and `--json`, not offered over MCP. A usage error SHALL exit with 2, with no open. The system radio IO SHALL have a packet opener.

Tests: `the_help_lists_the_three_commands_and_says_that_ctrl_c_waits`, `radio_read_is_not_offered_over_mcp`, `an_existing_out_and_a_usage_error_open_no_device`, `the_io_has_a_packet_opener`, `the_manifest_has_usb`

#### Scenario: Usage error
- **WHEN** `radio-read` gets no OUT, an extra argument or an unknown option
- **THEN** the exit code is 2 and the fake opener records no open call

#### Scenario: System transport
- **WHEN** the system radio IO is made and the manifest is read
- **THEN** the IO has a packet opener, and `[dependencies]` holds the feature `usb`

#### Scenario: No MCP tool
- **WHEN** the tool tier of `radio-read` is asked
- **THEN** it is not offered
