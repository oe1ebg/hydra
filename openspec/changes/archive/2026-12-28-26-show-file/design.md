## Context

The pack has `parse` for a file (bare, plain or protected) and `render` for an image and an audience. Local render
output shows unknown bytes with content, apart from the bytes of the five table nodes that it hides already. The
request is a command that shows this document and never shows hidden or unknown content.

## Decisions

1. **Name and audience.** The command is `show`; the prefix `radio-` stays for commands that open a radio. The
   default audience is local, and `--shared` makes the output for another person.
2. **Unknown bytes by place and length.** A new render option `hide_unknown_content`, off by default, makes the local
   output show every unknown-bytes entry outside the hidden ranges as name, offset and length. `show` always sets it,
   in text and in JSON. With the option off the document is the same as before (H11.6). The bytes after the end of a
   name are a decoded value of the table, not unknown bytes: JSON keeps them as H10 gives them, and the text shows
   only the mark.
3. **No reveal.** `show` never sets `reveal_hidden` and has no option for it. A hidden range shows the kit's marker.
4. **One document.** The text and the JSON come from the document of `render`. The product holds no list of nodes,
   offsets or ranges. The text formatter walks the document: an object with scalar members is one line; a list is one
   line for each item; a nested value is a block. A string under a key `hex`, a key that ends in `_hex` or the key
   `after_terminator` shows `[hex, N bytes]`. The marker shows `[hidden]`. Every other string is quoted with the
   debug escape of the standard library. The node lines are the only part that is not generic.
5. **File limit.** At most 64 MiB (open fact: no real file is this large). The type is checked before the open, and
   the read takes at most the limit plus one byte.
6. **Model values.** The model code, the model string and the firmware version show as the file module gives them,
   each marked unconfirmed (open). The display name is never shown.
7. **Table records that do not decode.** Their bytes stay hidden in local output (the owner's decision of
   2026-12-27, H10.10).
8. **Node counts.** The node line shows the record count and the data length of the document. The unknown count is
   the sum of the lengths of its unknown entries without the marker. The hidden count is the sum of the lengths of
   its unknown entries with the marker and of its declared fields that show the marker. Both sums cover the records
   and the bytes outside them.
9. **Errors.** The stable code is the pack's reason (`FileError::reason`, `DirectoryError::reason`) or one of three
   codes of the product: `file_not_read`, `not_a_regular_file`, `file_too_large`. The message is fixed text. With
   `--json` the error is an object with `code` and `message` on stdout and the path is not written; in text mode the
   path is in the stderr line only.
10. **Output errors.** A closed pipe ends with 0 and no text. Another write error gives 1.
11. **Test images.** The file reader accepts one image variant (three modules). The generator makes the show images
    with two more small modules, so each image opens as a bare file, in a plain container and in a protected one.
    The test builds containers with the pack's builder and names the key constant, not its value. The pipe test makes
    a FIFO with the system tool `mkfifo`, so no crate is added.

## Open facts

The 64 MiB limit, the model string and firmware version as stored, and the hidden undecoded table records are not
confirmed. They are marked unconfirmed in the specs.

## Rejected alternatives

- A reveal option in this version: the owner decides it later.
- Printing the text from the raw image: it needs a copy of the pack's offsets in the product.
- Hex in the text: it would show content that the rules of unknown bytes keep out.
- A new crate for the FIFO test: the system tool does the job.

## Consequences

- A struct literal of `Options` in a test needs the new field.
- A later table or field shows in the text with no change of the product.
