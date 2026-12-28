## Context

The kit's driver runs an identify session behind the gate of the empty session (no opt-in, no target, no bound).
A pack supplies the identify machine through `DriverPack`. The declared identify sequence of the pack holds connect
and the identity queries. The owner's approval settled the points below.

## Decisions

1. **Six frames.** The run sends connect, then query_block, query_model and query_string with index 00, 04 and 09,
   each once. All six are entries of the read allowlist for both product ids. The kit's gate of the empty session
   has no target, and it then ignores the targets of an entry. The machine is fixed and the DriverPack is private,
   so no other frame can come from it. Source kind: radio. Identity queries need no fixed order and do not change
   the radio (unconfirmed).
2. **Machine in the pack, driver in the kit.** The machine only turns events into actions. It uses the pack's
   `Assembler` and `AnswerChecker`, so extra bytes, a wrong number, a wrong opcode, a status error and a checksum
   error end the run at the step. It has no retry. The step timeout is the declared 3000 ms.
3. **DriverPack on the private gate type.** The type is private to the crate. One public function, `identify`,
   takes a packet opener and a clock. The read, prepared-read and write machines give a pack error, and every model
   reports read and write as not allowed.
4. **Result.** Four values: model text, firmware (not known), family and model status. The machine gives the kit's
   identity with size 0 and an empty firmware.
5. **Model text.** UTF-16LE from offset 8 of the answer payload, up to the first zero unit. This is the form of the
   synthetic generator, not confirmed on a radio (open). A text that does not decode, is empty or holds a
   character outside printable ASCII is an unexpected answer at query_model. With another text form, private bytes
   could show as other characters: this check stops an ASCII text that is read as UTF-16LE. It does not stop bytes
   behind a text without a zero unit when they are printable ASCII in UTF-16LE.
6. **Family.** Declared patterns over the model text and the firmware text, each with a status, a source kind and
   a verdict. The first family has two model-text prefixes, both confirmed on real radios (source kind: radio). The
   second product id belongs to the older family (one radio, unconfirmed), and no pattern of that family is declared
   (issue 10). The decision function takes the pattern list, so tests pass a synthetic list. The product id and the
   user never set the family. If the deny-list check refuses the prefix texts, no pattern is declared and the family
   is not known.
7. **Model status.** From the models list of the version declaration, by an exact compare. The real model texts did
   not arrive, so the list is empty and every real model is unknown (open).
8. **Private values.** The whole query_block answer, every string answer and every byte of the model answer outside
   the model text are private. They are checked and dropped, and they reach no result, output, error or log, not
   even as a hash. The string answers are dropped because no index is confirmed as the firmware version (open).
9. **Command name.** The kit reserves `identify`. The built-in identify cannot show the family or the status, and its
   capture and wire-log options would store private values. So the command is `radio-info` until the kit's identify
   can show both and can mask private answers.
10. **No radio in the product.** `Product.radios` is empty, so each built-in radio command refuses before it opens a
    device. The kit of the product has no pack, so no built-in file command decodes an image. One kit gap stays open:
    `capture export` does not use the packs, and its error text quotes a part of a file that is not a capture. Such a
    file can be an image. A kit extension cannot replace or switch off a built-in command, so the fix belongs to the
    kit. Reported, not worked around.
11. **Kit gaps for identify.** See the delta of `read-gate` H4.7. No enter frame is sent, so the gaps of the enter
    step cannot occur. The checks at open refuse stale bytes. The pack's assembler refuses extra bytes. The error
    names the step and the kit's reason and shows no status number. Every gap stays open for the codeplug read.

## Open facts

The model text form, the meaning of the string and block answers, and the verified model texts are not confirmed.
The status of each is "unconfirmed" in the specs.

## Rejected alternatives

- A session loop or an opener in the pack: the kit has both.
- Showing the block or string answers behind an option: private values would reach logs.
- Setting the family from the product id: the second product id is unconfirmed and the older family has no pattern.

## Consequences

- A bench session with a real radio follows later, with the owner's go in that session (S3).
- The firmware is always not known and every model is unknown until a later change names them.
