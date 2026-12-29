## Why

The first goal of hydra is one read of a real radio. The identify run exists. This change adds the codeplug read of a
first-family radio: `hydra radio-read OUT` identifies the radio, reads the packed codeplug stream through the kit's
prepared-announced read, unpacks it in memory and writes the bare image to OUT. Nothing goes to the radio except the
ten frames of the read allowlist.

## What Changes

- New capability `codeplug-read` (capability 6): the start rule (family, status, flag, product id), the frames, the
  unpacker, the checks of the image, the saved files, the interrupt and the output.
- The pack gets a prepared machine (connect step, discard window, size bound hook), an image identity, a read allowance
  for first-family models only, a product id check at the open of the read, and its own LZMA1 decoder.
- `read-gate` H4.3, H4.6 and H4.7 change: the static bound, the product id enforced by the pack, and the gaps of the
  kit that the read settles.
- `radio-identity` H5.3 and H5.4 change: a second public function and the read allowance.
- `frame-protocol` H3.2 and H3.8 change: schema 1.3.0, the connect step and the discard window of 50 ms.
- `product-cli` H13.1 changes and H13.19 and H13.20 are new: the command `radio-read`.
- A generator for synthetic packed streams in `conformance/stream`, compared by `tools/ci.sh`.

## Out of scope

- Any write path. The write set stays empty and no model has the write allowance (S2).
- A session with a real radio (bench session 2, the owner's go in that session).
- The firmware text and the older family.
- A new dependency. The decoder is the pack's own.

## Kit layers used

The kit's gate, the prepared-announced read of the driver (`ReadMode::PreparedAnnounced`) with `PreparedHooks`, the
interruptible identify and read entries, the backup folder rules, the kit's fake USB and the command line layer
(`Extension::opens_radio`, `run_radio`). The lost reason of an identity that is none is a gap of the kit, recorded in
the design.
