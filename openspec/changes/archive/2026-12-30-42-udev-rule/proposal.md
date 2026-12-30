## Why

On Linux, a user has no access to the USB device of the radio until a device permission rule is installed. The
permission error told the user to give access but not how. Issue 42 asks for the rule in the program and in each
archive.

## What Changes

- New command `udev-rule` (H13.26, H13.27): it prints the rule file. With `--json` it gives `{name, text}`.
- The rule is the tracked file `packaging/linux/70-hydra.rules`. The command embeds it at build time (H13.28).
- The rule matches only the vendor id and the product ids of the pack's USB declaration, with the tag `uaccess`
  (H13.29).
- The dist configuration puts the rule file into each archive. The dist plan check requires it (H13.28).
- The program help lists four commands (H13.1, H13.23). The permission message names the command (H13.24).
- The README has a Linux section (H13.30).

## Out of scope

- A test on Linux with a radio. The rule is not tested yet on Linux with a radio.
- A frame, a gate rule, the read allowlist, the protocol declaration, a write path, a change of the pack.
- Installing the rule: the command prints and writes no file.

## Kit layers used

The kit's command line layer (extension, global `--json`) and the fake USB for the tests. No kit change.
