## Why

The first goal of hydra is one read of a real radio. Before the codeplug read, the program must tell which radio
answers: the model, the family and the status of the model. This change adds the identify run of the pack and a
first program, `hydra`, with one read-only command, `radio-info`. It sends only the six identity frames that the
read allowlist already admits, and it enters no read mode.

## What Changes

- New capability `radio-identity` (capability 5): the pack module `identity` runs the kit's identify over the kit's
  packet opener. It checks every answer, reads the model text and decides the family by declared patterns and the
  model status by the version declaration. It drops every other value of the identity answers as private.
- New capability `product-cli` (capability 13): a new workspace member builds the program `hydra` with the kit's
  command line layer. It has one extension, `radio-info`, that shows model, firmware, family and model status.
- `read-gate` H4.7 changes: the kit gaps are settled for the identify run only. Every gap stays open for the
  codeplug read.
- The pack gets a private kit `DriverPack` with an identify machine. Its read and write machines give a pack error.
- A new dependency of the product crate: `rigpack-cli`, at the pinned kit commit, with what it adds to the lock
  file. The pack names `rigpack-spec` (already in the lock file) for the kit's region and status types.
- README gets a short usage section.

## Out of scope

- The codeplug read, any read mode, any write path. The write set stays empty.
- Verified model texts: the models list stays empty, so every real model has the status unknown.
- The firmware text: no string answer is confirmed as the firmware version, so the firmware is always not known.
- The older family patterns: none is declared (issue 10).
- A session with a real radio. It needs the owner's go in that session (S3).

## Kit layers used

- `rigpack-proto`: `DriverPack`, `Machine`, `Action`, the gate and the model status.
- `rigpack-io`: `Driver::identify_packets`, the packet opener, the report functions and the fake USB (test only).
- `rigpack-cli`: `Product`, `Extension`, `run` and the error report.
- Gaps, not worked around: the kit's session does not refuse bytes behind a frame, and the hook error has no text.
  The pack's own `Assembler` refuses extra bytes inside the identify machine.

## Impact

- Safety paths are touched: `packs/hytera/src/proto/**` (safety rules S1, S2, S4, S5). The owner approved the plan.
- One new direct dependency, `rigpack-cli`, and `rigpack-spec` named by the pack. CI never talks to a radio.
