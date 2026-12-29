## Why

The tables show only names and zones. The owner approved the field tables of the digital channel (node 38), the
analog channel (node 39) and the contact (node 704) of the first family. The pack decodes them now, so that one read
of a radio can show frequencies, tones, power, colour code, slot, the transmit contact and the contact numbers.

## What Changes

- Declare 162 fields of nodes 38, 39 and 704 in the code table and in the kit dictionary (H10.1). Source kinds:
  `vendor-program`, plus `vendor-file` for the fields that vendor files also show.
- Bit fields, with the low 12 bits of a u16 as one case (H10.14). Bits that no field explains are unknown bits (H9.6),
  hidden like unknown bytes in local output (H10.10, H11.6).
- Numbers with unit and stored number, closed ranges and value lists (H10.6). Frequencies in Hz (H10.15). Tones (H10.16).
- The transmit contact resolves to a live contact by its physical slot (H10.8). Other references show numbers
  (H10.17). Revert channels (H10.18). Phone numbers (H10.19).
- `hydra show` lists the new fields and counts each byte once, with a new count `decoded` (H13.13).
- The generator makes three new samples, and the MANIFEST holds their tables (H10.13). The bytes of the old samples stay.

Out of scope: any write path, the resolution of references to nodes 78, 108, 109 and 122, a field that the request
does not name, shared output (it stays as it is). No rigpack layer is new. The change uses the kit's dictionary
(mask, scale, unit, range, zero_value, source kind `vendor-program`), the unknown-bytes support and the marker. The kit
accepts all of them, so there is no kit gap.

## Impact

Local output has more fields and a member `unknown_bits` in a record. The text of `show` has one more count in each
node line. Shared output is the same.
