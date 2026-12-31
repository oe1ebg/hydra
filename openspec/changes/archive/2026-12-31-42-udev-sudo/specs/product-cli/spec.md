## MODIFIED Requirements

### Requirement: H13.30 README Linux step
The README SHALL have a Linux section with the steps to install the rule, and it SHALL NOT use the phrases of H13.22.

Tests: `the_readme_has_the_linux_steps_in_order`

#### Scenario: Steps
- **WHEN** the README is read
- **THEN** the steps are in this order: print the rule with `hydra udev-rule` or copy the file from the archive, put it into `/etc/udev/rules.d/` with the same file name, run `sudo udevadm control --reload-rules`, run `sudo udevadm trigger` or connect the radio again, and check with `hydra radio-info`
- **AND** it says that the user must keep the file name, that the rule gives access to the user at the seat with no group and no root for hydra, and that it is not tested yet on Linux with a radio
