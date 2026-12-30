## Context

The rule must match the pack's USB declaration, and there must be one source for it.

## Decisions

- With `--json`, `udev-rule` prints one object `{name, text}`. In text mode it prints the raw file.
- The rule file is `packaging/linux/70-hydra.rules`. Each line matches `SUBSYSTEM=="usb"`, `ENV{DEVTYPE}=="usb_device"`,
  `ATTR{idVendor}` and `ATTR{idProduct}` of the device itself, and adds `TAG+="uaccess"`. The name sorts before
  `73-seat-late.rules`, which applies the seat tag.
- A test compares the ids of the rule with `hydra_pack::usb_settings()`, so the rule cannot drift from the declaration.
- The dist plan check requires the rule file as an asset of each archive, so the condition stays checked.

## Rejected

- A rule with a group or MODE: it needs a group setup and gives access to more than the seat user.
- A second copy of the rule in the source: it can differ from the file.

## Consequences

The rule is not tested yet on Linux with a radio.
