## Why

The owner read a second radio model on Linux on 2026-12-29: radio-info and radio-read were good. The pack lists only
the first model as verified, so the second model still needs `--allow-untested-model`.

## What Changes

- The version declaration lists the second model text, `HM785-000G000D-0B00DC-Uv-H-K`, as verified (H5.8). The status
  still comes from an exact compare. No model gets a write allowance (H5.4).
- `radio-read` reads each listed model without the flag. A first-family text that differs from a listed text in one
  character still needs the flag (H6.2).
- The generator of the synthetic streams makes one more pair, `image_listed_2`, whose header holds the second model
  text. The existing pairs stay byte for byte the same.
- The Purpose texts of `codeplug-read` and `radio-identity` record the Linux results next to the macOS results.
- The README names both verified models with the system of each test, and limits the advice after Ctrl-C by command
  (H13.25).
- In the proto driver, only the test module changes: its test covers both models.

## Out of scope

- A frame, the step order, a gate rule, the allowlist, the protocol declaration, the decoder, a write path.
- Ctrl-C on the second model, and Linux access without device rights: not tested.

## Kit layers used

The gate, the prepared-announced read and the fake USB. No kit change.
