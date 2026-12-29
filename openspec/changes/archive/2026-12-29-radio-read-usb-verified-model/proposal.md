## Why

The owner's first real read on 2026-12-29 showed two faults and gave facts. The program had no USB packet opener in its
normal build, because the kit CLI feature `usb` was only on through a dev-dependency. The one listed model was still
unverified, so each read needed `--allow-untested-model`. The session also settled several facts that the specs called
unconfirmed.

## What Changes

- `product/Cargo.toml` turns on the feature `usb` of `rigpack-cli` in `[dependencies]`. Two product tests hold it (H13.19).
- The pack's version declaration lists the one model as verified, date 2026-12-29. Every other text stays unknown
  (H5.8). `radio-read` reads the verified model without the flag; an unverified or unknown model needs it; an unknown
  family stays refused (H6.2). No model gets a write allowance (H5.4).
- The Purpose of `codeplug-read` records the decoder results over recorded reads of both models and the session results
  of the owner (source kind radio, one radio, macOS). The Purpose of `radio-identity` and the README say the same.
- A test in the test module of the proto driver holds the allowance of the verified model. No other code of that file
  changes.

## Out of scope

- A frame, the step order, a gate rule, the allowlist, the protocol declaration, the decoder, a write path.
- The facts "the last block ends exactly at the announced stream length" and "model text at 0x3C equals the identity
  answer": they keep their source kinds, because the session did not name them.

## Kit layers used

The kit CLI with its `usb` feature, the gate, the prepared-announced read and the fake USB. No kit change.
