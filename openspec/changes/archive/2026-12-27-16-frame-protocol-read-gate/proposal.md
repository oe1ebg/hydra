## Why

The first read of a real radio needs the frame layers and a gate that admits only the approved read frames.
Without them, the pack cannot build a request, cannot tell a good answer from a damaged one, and cannot show that
no other frame reaches the radio. This change adds both, for the first family and, with fewer frames, for the second
platform. It sends nothing itself: every frame goes through the kit's gate.

## What Changes

- New capability `frame-protocol` (capability 3): the pack module `proto` builds the outer packet and the inner
  frame, assembles an answer by the outer length, and accepts an answer only when every check passes, in the
  order outer, inner, opcode, status, exact length. It handles the error answers of the radio, the packet-number
  window, the length checks, the step timeouts and the block retry, and it keeps payload bytes out of errors.
- New capability `read-gate` (capability 4): the read allowlist for product id 0x0A11 (ten entries) and for
  0x0A12 (six entries), each entry pinned over the whole envelope, the session bound of the block read, the deny
  entries with their reasons, no write path, and the leave step declared with the kit's `prepared_read` members.
- `usb-discovery` H2.7 changes: the empty-allowlist test is replaced by a test that pins the write set to empty and
  the allowlist to the approved entries.
- `packs/hytera/spec/protocol.json` moves to the kit's schema 1.1.0. The placeholder framing, step and sequence are
  replaced by the real ones.
- An independent Python generator in `conformance/frames/` makes the synthetic transcripts. `tools/ci.sh`
  compares a fresh copy of that folder.
- A fake radio without I/O, in `packs/hytera/tests/support/`, answers the read path and can be told to fail.

## Out of scope

- Any write path and any bypass of the gate. The write set stays empty.
- The read sequence as a product (capability `codeplug-read`), the identity values (`radio-identity`), the CLI.
- The kit gaps below. They are reported to the owner, who writes the rigpack issues.

## Kit layers used

- `rigpack-proto`: the protocol declaration (schema 1.1.0), the framing kind that reads a length prefix, the gate
  with its structured entries, the named session bound and the pack refinement, and the `prepared_read` members
  `enter`, `leave` and `block_retry`.
- `rigpack-io`: the driver, the opener and the fake USB (test only).
- Gaps, not worked around: (1) no leave frame when the enter answer is lost or bad. (2) The prepared read has no
  connect step before enter. (3) Stale bytes are not discarded at open. (4) No checksum kinds for both checksums
  (rigpack#473): a pack refinement checks them and only narrows.

## Impact

- No new dependency. Safety paths are touched: `packs/hytera/spec/protocol.json` and `packs/hytera/src/proto/**`
  (safety rules S1, S2, S5). The owner approved the plan before this change was written.
- Live reads stay blocked by the kit gaps above. CI never talks to a radio.
