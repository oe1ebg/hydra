## MODIFIED Requirements

### Requirement: H13.28 One source for the rule
The rule SHALL be in one tracked file in the folder for Linux packaging, and the command SHALL embed it at build time. The product source SHALL hold no second copy of the rule or of the USB ids. Each release archive SHALL hold the file.

Tests: `the_product_source_holds_the_rule_only_through_the_embed`, `the_dist_configuration_includes_the_rule_file`, `test_archive_without_the_rule_file`

#### Scenario: Embed
- **WHEN** the output of the command is compared with the file
- **THEN** they are equal byte for byte

#### Scenario: Archive
- **WHEN** the dist plan is checked
- **THEN** the check fails for a plan in which an archive does not list the file as an asset, and passes when all three archives list it

### Requirement: H13.30 README Linux step
The README SHALL have a Linux section with the steps to install the rule, and it SHALL NOT use the phrases of H13.22.

Tests: `the_readme_has_the_linux_steps_in_order`

#### Scenario: Steps
- **WHEN** the README is read
- **THEN** the steps are in this order: print the rule with `hydra udev-rule` or copy the file from the archive, put it into `/etc/udev/rules.d/` with the same file name, run `sudo udevadm control --reload-rules`, run `sudo udevadm trigger` or connect the radio again, and check with `hydra radio-info`
- **AND** it says that the user must keep the file name, that the rule gives access to the user at the seat with no group and no root for hydra, and that it is tested on Linux (Debian 13, x86_64) with one HM785, product id 0x0A11, and not tested with product id 0x0A12 (source kind: radio)
