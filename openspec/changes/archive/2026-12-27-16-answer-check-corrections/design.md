## Context

The change `16-frame-protocol-read-gate` (archived) lists the kit gaps of the prepared read. A review ran the pack's
declaration with the pinned kit's own session over its fake USB and found four more. This design adds them to that
list. It also corrects one sentence of the archived design: the hint of a bad enter answer is only in the pack's own
error and does not reach the user through the kit.

## Decisions

1. **Record the gaps, do not work around them.** Each gap below is a condition of the change that adds a live read.
2. **Status before size, for every data answer.** The identity answers now follow the stated order: a status that is
   not 0 is a status error for a payload of any size.
3. **Lengths in debug output.** The assembler can hold the serial number or the codeplug, so its debug text gives the
   number of buffered bytes and the step.

4. **The string answer must repeat the index** (owner's decision of 2026-12-27). All string queries have the same
   opcode and answer size, and a late answer can be inside the number window. Without this check a late answer to
   index 0 passes as the answer to index 4. The answer holds the index in payload bytes 4 to 7, 32 bits
   little-endian: confirmed on two radios for 0x0A11, unconfirmed for 0x0A12 (one radio only). The check applies to
   both. Another index is an error of its own, never retried.

## Kit gaps

These add to the gaps of the archived design (no leave after a lost or bad enter answer, no connect step before enter,
no discard of stale bytes at open, no hint on a timeout):

1. **No product id in the identify step.** The kit's identify step uses an empty session. A gate without a target
   ignores the targets of an entry, so it also admits the enter, prepare and leave frames for product id 0x0A12. The
   pack's gate check refuses them, but no transport uses that check. A block read stays refused (no bound), and so
   does every frame outside the ten entries. Rule: hydra gets no driver pack before the identify step can take a
   target or the product id is checked when the device is opened.
2. **A late answer is joined with the leave answer.** After a failure the kit gives the pack all bytes that followed
   the leave frame as one piece. A late answer before a good leave answer makes the leave "unanswered". After a
   complete read the late answer is taken for the leave answer: the read fails and gives no image. The leave frame is
   sent once in both cases.
3. **Extra bytes are not refused.** The kit's framing cuts the frame by its length and gives no error for the bytes
   behind it. The read ends as good without them. Only the pack's assembler refuses them, and the kit does not use it.
4. **No text in the hook error.** The kit's hook error has three values and no text. The password text, the status
   and the hint to switch the radio off and on stay in the pack's error and do not reach the user.

## Rejected alternatives

- Session code in the pack that closes the gaps: it is a second copy of a kit layer.
- Only a note in the pull request: the change that adds the live read would not find it.

## Consequences

- The four gaps block a live read, not this change. No frame can be sent today: hydra has no driver pack.
- The read allowlist and the gate do not change: ten entries for 0x0A11 and six for 0x0A12.
