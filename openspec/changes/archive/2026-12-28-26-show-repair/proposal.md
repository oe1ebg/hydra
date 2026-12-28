## Why

The review of `hydra show` found faults. The error line prints the path raw. The open can wait for ever on a pipe that
takes the place of the file. A header text shows its padding bytes. The line for no tables gives one reason for three
cases. Four behaviours that are right had no test. The README text was wrong in places.

## What Changes

- `product-cli`: H13.8 (the type is checked before the open, the open does not wait, the opened file is checked
  again), H13.10 (a header text shows its text up to the first zero byte and the rest by length), H13.13 (the line for
  no tables says why), H13.16 (the path in the error line is escaped; the note says that local output is private).
- `secret-data`: H11.6 (with `hide_unknown_content` on, the three header text fields show text and length, not hex;
  the sentence "The raw image that hydra saves SHALL stay complete" comes back).
- The pack gets two small functions: the layout of a name, and the answer to "has this layout tables".
- Four tests for behaviour that is right today, and the README text.

## Out of scope

- Memory use for very large tables, and direction marks in the JSON.
- A change of the file module (H7.9) and of the kit format attributes.
- A new dependency.

## Kit layers used

- `rigpack-cli` (`Extension`, `Call`) and `rigpack-codec` (the redaction marker). No gap in the kit is found.

## Impact

- No safety path and no protected path is touched. The default render document does not change.
