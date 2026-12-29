## Context

A first read of a real radio on 2026-12-29 gave results. This change moves the specs and the version declaration to
match them. No behaviour of the read path changes.

## Decisions

1. **Feature in the normal dependencies.** Cargo unifies features of dependencies and dev-dependencies, so a test build
   would hide a feature that is only in dev-dependencies. A product test reads the manifest and checks `[dependencies]`.
   The entry uses a dotted key (`rigpack-cli.features`) next to `rigpack-cli.workspace = true`.
2. **Date.** The date in the version declaration becomes 2026-12-29; its `spec_version` stays.
3. **Source kinds that stay.** "The last block ends exactly at the announced stream length" and "model text at 0x3C equals
   the identity answer" keep their kinds. The offset 9 warning stays as behaviour (H6.11).
4. **Archive.** The archive is never edited. This design records the results; it does not change an archived design.

## Results with their source kind

| Result | Source kind | Limit |
| --- | --- | --- |
| Dictionary size at offset 1 is 4096 | radio, both | every recorded read |
| Length at offset 9 is the stream length; no warning | radio, both | |
| A radio ends its packed stream with no end marker, no unused byte, final code value 0 | radio, both | |
| Second open without a USB reset is good (after another session, and between identify and read) | radio | one radio, macOS |
| The read is good without the two requests that H4.1 leaves out | radio | one radio, macOS |
| Two reads of an unchanged radio give the same image; a full read takes about 4 seconds | radio | one radio, macOS |
| Ctrl-C: leave frame answered, no file, radio worked without a restart | radio | one radio, macOS |

The discard window of 50 ms stays a design value.

## Safety

The read allowlist is unchanged: ten entries for 0x0A11 and six for 0x0A12. The gate refuses every other frame. The write
set stays empty.
