## Why

Stage 1 needs the layout of an image before any field is decoded. The directory says where each node is, how long
its records are, and which records are live. Without it, a reader would guess record sizes from the model, and a
record that a delete left behind would look like a live one. This change reads the directory from the image alone.

## What Changes

- New capability `image-directory` (capability 8): a pack module that works on image byte buffers.
- It reads the image header, the module table, the module headers, the node tables and the 22-byte node headers.
  It lists each module and node with id, record count, record length and position.
- The record length is the data length L divided by the record count N, both from the node header.
- Each record is live, stale, empty or, in a node with k = 0, unlisted, and every byte is kept. Logical and
  physical positions resolve to records.
- An inconsistent directory gives findings, and the rest is still read. The narrow format is reported as not
  supported.
- An independent Python generator in `conformance/directory/` makes the synthetic images and a MANIFEST.
  `tools/ci.sh` compares a fresh copy of that folder and keeps it out of the vendor-file comparison.

## Out of scope

- The meaning of any node, the inner structure of the records of a node with sub-nodes, and per-field
  reference encodings.
- Layout generations, decryption, the compressed stream and the CLI.
- The narrow directory format: it is reported, not decoded.
- The vendor-file spec stays unchanged.

## Kit layers used

- None. The module is plain code on byte buffers.
- Gaps: none found.

## Impact

- No new dependency. No safety path is touched. The pack sends no frame and opens no device.
