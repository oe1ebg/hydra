## Context

The tables declared names only. The new fields share bytes, hide parts of bytes, and need three kinds of
presentation (list, number with unit, text of a tone or a number).

## Decisions

- One field table in the layout module, with a mask and a presentation kind for each field. The dictionary gets mask,
  unit, scale and range where the kit expresses them. Value lists stay in the layout module, because the dictionary
  would need an enum file for each list. A test compares both tables.
- A field with a mask holds only its own bits in its stored form. The bits of a partly decoded byte that no field
  explains are `unknown_bits` entries (offset and mask). They show the marker in local output, like unknown bytes,
  and their content only with `reveal_hidden`. Shared output shows offset and mask only.
- A scaled number shows its decoded value, its unit and the stored number. Integer arithmetic only.
- The phone number field covers its length byte and 16 digit bytes. Its stored form holds the length byte and the digits
  that the length counts. The other digit bytes can hold an older number: they show the marker in `tail_hex`
  (owner's decision), also when the length is above 16.
- A transmit contact is a 1-based physical slot of node 704. It resolves only to a live record. Stale, empty,
  unlisted and out-of-node slots give `not_resolved` and no name.
- The text of `show` counts each byte once: `decoded`, `unknown` (also a byte with some unknown bits) and `hidden`.
- The rssi threshold decodes the stored numbers 80 to 124, as -80 to -124 dBm, as the request says.

## Rejected

- Hide the whole byte of a partly decoded byte: it would hide declared fields.
- Count a phone number by its digits in unknown bytes: the place of unknown bytes in shared output would show the length.

## Consequences

The local JSON is larger. The sample with the most digital channels (10) gives about 290 kB with `--json show`.
Some fields are unconfirmed; the request marks them.
