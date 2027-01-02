## MODIFIED Requirements

### Requirement: H13.3 No built-in radio access
The product's radio list SHALL be empty, so every built-in radio command (identify, read, write, restore and the rest) SHALL refuse before it opens a device. The product's kit SHALL hold no file format, so no built-in file command decodes an image. The built-in `capture export`, and its MCP tool, SHALL NOT quote a file that is not a capture.

Tests: `the_built_in_radio_commands_refuse_before_they_open_a_device`, `the_kit_holds_no_pack_so_no_file_command_decodes_an_image`

#### Scenario: Built-in commands
- **WHEN** the built-in identify, read, write or restore runs
- **THEN** it gives a refusal and the fake opener records no open call

#### Scenario: Not a capture
- **WHEN** the built-in `capture export`, or its MCP tool, gets a file that is not a capture, for example an image, with a planted pattern in it
- **THEN** the command exits with a non-zero code, in text mode and with `--json`, and the MCP call gives an error
- **AND** the pattern is in no stdout, no stderr, no MCP answer and no file that the command writes, and no device is opened

Tests of this scenario: `a_file_that_is_not_a_capture_is_in_no_output_of_capture_export`, `a_file_that_is_not_a_capture_is_in_no_answer_of_the_mcp_tool`
