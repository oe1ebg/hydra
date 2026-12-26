## Why

Stage 1 reads codeplug files that the vendor software saved. The pack needs to open them before any decode work.
The files come in three kinds. A reader that guesses on damaged input would hide real faults, so each damage and
each unusual file gets its own stated outcome.

## What Changes

- New capability `vendor-file` (capability 7). The pack implements the kit's `Format` trait on byte buffers.
- It detects a protected vendor container, a plain factory container and a bare image. It returns the image
  byte for byte, the container fields and four image header values.
- It decrypts the body of a protected container with its own small cipher (AES-128, 4 rounds) and one fixed
  16-byte key, defined as one named constant in the pack's code.
- Unknown input, damage, an unknown image variant and a body that does not decrypt to an image each get a
  distinct reason. Unusual but readable files open with a finding, and every byte is kept.
- Parse then build gives the input bytes again.
- Synthetic test files and a deterministic generator in `conformance/`. `tools/ci.sh` checks them.

## Out of scope

- The compressed stream that some radios send. It belongs to `codeplug-read`. It is refused as unknown here.
- Other input formats of the vendor software. They are refused as unknown.
- Decoding of section A, the directory or any table of the image. The image is opaque.
- The private values of the image header. They belong to `secret-data`. No tracked file returns or describes them.
- A checksum or trailer: none is confirmed.

## Kit layers used

- `rigpack-codec`: the `Format` trait, `Detected` and `Parsed`.
- Gaps: none found.

## Impact

- No new dependency. The cipher is own code.
- No safety path is touched. The pack sends no frame and opens no device.
