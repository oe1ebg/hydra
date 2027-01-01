## Why

The Linux access rule is now tested with a real radio, but the README and H13.30 say that it is not. Releases also drop
the Intel Mac build, so H13.28 names one archive too many.

Test of 2027-01-01 (source kind: radio; Debian 13, x86_64, one HM785, product id 0x0A11): without a rule, `radio-info`
ended with exit code 1 and the permission message. With the rule installed as the README says, it showed the five
lines, also after a new connection of the radio. The user with the active session at the seat got the access.

## What Changes

- README, H13.30 and its test state the tested system and radio, and that product id 0x0A12 is not tested.
- H13.28 names three archives: the release has no `x86_64-apple-darwin` build any more.

## Out of scope

- The rule lines and the `hydra udev-rule` command.
- A test with product id 0x0A12.

## rigpack layers

None.

## Capabilities

### Modified Capabilities

- `product-cli`: H13.28 (three archives) and H13.30 (the tested system and radio).
