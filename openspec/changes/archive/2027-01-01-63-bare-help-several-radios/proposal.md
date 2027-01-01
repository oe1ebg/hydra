## Why

A bare `hydra` call gives a usage error, and a user with two radios on the USB gets the kit's raw text. H13.2 also
names the wrong opener.

## What Changes

- New H13.31: a call with no argument prints the help and exits with 0. A library function does it, and the binary
  uses it. Other calls stay with the kit.
- H13.24 changes: several supported radios give the user message for them. The kit's text stays the detail, and the
  code and exit code stay. `radio-read` opens no device and makes no OUT file.
- H13.2 changes in wording only: the opener is the product's opener (the kit's USB opener with the pack's USB
  declaration).

Closes #63.
