## Why

The owner gave the first real model text. The pack lists it, so the status shows that a radio has shown it, and no
more.

## What Changes

- `radio-identity`: H5.8 (the declaration lists exactly one model as unverified, every other model is unknown),
  H5.6 (the source kinds of the model text form are generator and radio; the form stays unconfirmed).
- The pack's version declaration gets the model with verified false and the date 2026-12-28. spec_version stays 0.1.0.
- The Purpose of the spec and the README say the same.

## Out of scope

- Verified true, any read or write allowance, and any change of the decode rules.

## Impact

- No source file, safety path or protected path changes. The identity code already compares by exact text.
