## MODIFIED Requirements

### Requirement: H13.2 Command
The program SHALL add the read-only subcommand `radio-info` as a kit extension. It SHALL take no argument except the kit's global `--json`, SHALL call the pack's identify function with the kit's opener (built from the pack's USB declaration) and SHALL NOT be offered over MCP.

Tests: `radio_info_takes_no_argument_and_a_usage_error_is_exit_2`, `radio_info_is_not_offered_over_mcp`, `radio_info_shows_the_identity_as_four_lines`

#### Scenario: Name
- **WHEN** the command is named
- **THEN** it is `radio-info`, because the kit reserves the name `identify` and the built-in identify cannot show the family or the status

#### Scenario: Usage error
- **WHEN** `radio-info` gets an extra argument or option
- **THEN** the exit code is 2 and no frame is sent

#### Scenario: No MCP tool
- **WHEN** the tool list of the `mcp` subcommand is read
- **THEN** it does not contain radio-info
