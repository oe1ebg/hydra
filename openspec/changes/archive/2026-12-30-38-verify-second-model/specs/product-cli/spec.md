## MODIFIED Requirements

### Requirement: H13.25 README
The README SHALL show the new output of `radio-info` and `radio-read` and one error with a detail line, and SHALL NOT use the phrases of H13.22 for user output. It SHALL name the two verified models with the system of each test: the HP785 on macOS and the HM785 on Linux. After Ctrl-C in `radio-read`, it SHALL tell the user to follow the message of the program. The advice to disconnect the radio or switch it off and on after a failed run or Ctrl-C SHALL be for `radio-info`.

Tests: no test

#### Scenario: Examples
- **WHEN** the README is read
- **THEN** it shows the lines radio, model text, series, status, size and saved to, and one error with a detail line

#### Scenario: Models and Ctrl-C
- **WHEN** the README is read
- **THEN** it names both verified models with macOS for the first and Linux for the second, and it gives the advice after Ctrl-C by command
