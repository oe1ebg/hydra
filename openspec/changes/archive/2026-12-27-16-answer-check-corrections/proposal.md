## Why

The review of the frame layers and the read gate found three faults in the answer checks and four places where the
kit's session does not do what the specs say. One test hid one of these places. Nothing in hydra sends a frame today,
so no radio is affected. The owner approved the corrections on 2026-12-27.

## What Changes

- An identity answer (0x8205, 0x8203, 0x8201) with a status that is not 0 is refused as a status error, also when it
  has the size of a good answer.
- An answer to the string query 0x0201 is accepted only if it repeats the index of the request.
- The debug text of the assembler gives the number of buffered bytes, never the bytes.
- The specs state four more kit gaps, and that each is a condition of the change that adds a live read: the identify
  step does not apply the product id, a late answer is joined with the leave answer, extra bytes are not refused, and
  the hook error carries no text.
- The test of a late answer before the leave answer shows what the kit does. New tests cover the start of the number
  window after an accepted answer, the eight zero bytes of 0x8205, and extra bytes in the kit's prepared read.

## Out of scope

- The allowlists, the deny entries, the write set and the gate. They do not change.
- Any fix of a kit gap, any session code and any live read.

## Kit layers used

- `rigpack-proto`: the prepared read and its hooks, the framing and the gate. The gaps are in `design.md`. The owner
  writes the rigpack issues.

## Impact

- `packs/hytera/src/proto/answer.rs` (a safety path), one comment in `packs/hytera/src/proto/mod.rs`, the tests
  and their support, the transcript generator in `conformance/frames/`, and the specs `frame-protocol` and `read-gate`. No new dependency.
