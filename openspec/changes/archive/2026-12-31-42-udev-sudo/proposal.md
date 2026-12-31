## Why

A normal user cannot run `udevadm control --reload-rules` or `udevadm trigger`: both need root. The README Linux
section and the comment of the rule file gave them without `sudo`, so they fail as written.

## What Changes

- The README Linux steps 3 and 4 and the comment of the rule file name `sudo udevadm control --reload-rules` and
  `sudo udevadm trigger`.
- H13.30 in `product-cli` names the two commands with `sudo`.
- The test `the_readme_has_the_linux_steps_in_order` checks the commands with `sudo`.

## Out of scope

- The rule lines, the `hydra udev-rule` command and the install step with `sudo tee`.
- hydra itself still needs no root.

## rigpack layers

None.

## Capabilities

### Modified Capabilities

- `product-cli`: H13.30 names the udevadm commands with `sudo`.
