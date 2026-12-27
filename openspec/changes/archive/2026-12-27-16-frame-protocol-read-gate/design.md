## Context

The earlier spike (archived) showed that the prepared read fits the codeplug read and listed the kit gaps. The
owner's answers of 2026-12-27 settled the layout of the outer packet, the checksums, the error answers, the
never-sent list and the packet-number window. Source kind of every protocol fact: analysis of the vendor protocol
and of a radio; facts that one radio only showed are marked unconfirmed in the specs.

## Decisions

1. **Two layers in one module.** `proto` builds, parses and checks both layers on byte buffers. It opens no device
   and has no session loop. The kit's prepared read runs the steps: connect, identity queries, enter, prepare, block
   reads, leave. The pack declares them, with `enter`, `leave` and `block_retry` as the kit's `prepared_read`
   members (schema 1.1.0).
2. **Answer assembly by the outer length.** The kit's length-prefixed framing (offset 8, width 2, big-endian,
   value = frame length) reads IN transfers until the frame is complete. A length below 12 or above 1532 is refused
   at the header. Bytes behind the frame are an error and are never kept.
3. **Check order.** outer, inner, opcode, status, exact length. The first failed check is reported. No answer is
   repaired.
4. **Packet numbers.** Every request has number 0. The radio counts. With L the last accepted number and S the
   number of data requests since, an answer is accepted if L < N <= L+S. No wrap.
5. **Gate.** Each allowlist entry pins every envelope byte, both checksums and the exact size. The pinned kit has
   no checksum kinds for the two checksums, so a pack refinement checks them. It only narrows an entry. Deny
   entries with reasons are a second barrier. A frame that no list names is refused.
6. **Session bound.** The block read entry uses a named bound: address + length (no wrap) is at most the stream
   length of the prepare answer. Identity queries need no bound.
7. **No secrets in errors.** Errors name the step and the check, never payload bytes.

## Pack API used by the tests

`hydra_pack::proto` exports: `IN_BUFFER_SIZE`, `LOST_ENTER_HINT`, `Step`, `AnswerChecker` (`new`,
`with_last_number`, `expect`, `check`), `Assembler` (`new`, `push`), `AnswerError` (`check`, `step`, `may_retry`,
`Display`), `Refusal` (`deny_reason`, `Display`), `gate_check(product_id, frame, bound)`, `allowlist_entry_count`,
`outer_checksum`, `inner_checksum`, `connect_request`, `data_request`, `block_request`. None of them changes a
gate rule.

## Rejected alternatives

- A session loop in the pack: the kit has one; a second copy is a second layer.
- Repairing or guessing a damaged answer: unsafe for a radio that holds a codeplug.
- Admitting an opcode with a free payload: one free payload could carry a write.

## Consequences

- Kit gaps, reported and not worked around: no leave frame when the enter answer is lost or bad (the error tells
  the user to switch the radio off and on); no connect step before enter in the prepared read; no discard of stale
  bytes at open; no way to attach a pack hint to a timeout or a lost answer at a declared step (a lost enter
  answer ends with the kit's timeout error and without the hint to switch the radio off and on, while a bad enter
  answer carries the hint). They block a live read, not this change. The owner writes the rigpack issues.
- The read allowlist admits ten entries for 0x0A11 and six for 0x0A12 and no more.
