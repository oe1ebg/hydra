## Why

The directory of an image (capability 8) gives nodes and record lengths, but the pack does not yet say which
generation of the record layout an image has. It also has no rule for the bytes that must never leave the machine:
passwords, keys and identifiers. Before any field is decoded, the pack needs both: the layout from the image
structure, and the hidden ranges with redaction by default.

## What Changes

- New capability `layout-resolution` (capability 9): the pack names the layout of an image (first family, older
  family, older variant A or B, or not known) from the node ids and the record lengths of five deciding nodes. A
  layout that is not known or is a variant gives a finding and no refusal. A record that is shorter than its layout
  has absent fields, not zero fields. Bytes that no field explains are unknown bytes, kept without loss.
- New capability `secret-data` (capability 11): the pack declares secret and private ranges (whole nodes, spans
  inside a node, one header range), computes them for an image from its directory, and hides them in every output
  with the kit's marker `{"redacted": true}`. The option `reveal_hidden` shows them in local output. Shared output
  never shows them, and shows no content of a region with no declared meaning.
- The generator of `conformance/directory/` makes the new synthetic images and their MANIFEST lines.
- `spec/fields.json` declares the four layouts and the header range as the kit's declarations.

## Out of scope

- The meaning of any field, the tables of channels, contacts and zones, and the display name at a fixed offset (it
  is for `codeplug-tables` or `radio-identity` to say whether it is private).
- The command line flag that maps to `reveal_hidden` (`product-cli`).
- The place of the default passwords of the older family: it is not known, so no span is declared for it.
- Any write path, any frame, any live session.

## Kit layers used

- The layout declarations and the secret region of `spec/fields.json`, the redaction marker and the unknown-bytes
  entries of `rigpack-codec`.
- Gap: the kit declares regions at fixed offsets of a format. The ranges here are relative to a node, and the place
  of a node comes from the directory. The pack computes them itself and builds no copy of a kit layer. This is a
  rigpack issue for the owner to file: "a region that is relative to a container entry found at run time".

## Impact

- New dependency `serde_json` (already in the lock file through the kit), used for the kit's documents.
- No safety path is touched. The pack sends no frame and opens no device.
