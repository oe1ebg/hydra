## Context

The owner approved the field list on 2026-12-27. Sources of the facts: "analysis of vendor files". The facts of
the names, the zone name record, the member list record and the link by physical index are in the proposal of the
run. The link is unconfirmed.

## Decisions

1. **Declare the confirmed and the unconfirmed fields.** Each unconfirmed field carries its status in the
   dictionary (evidence mark `E`) and in every output. Node 35 bytes at +2, +8 and +12 stay unknown.
2. **Hide the undecoded bytes of the five nodes in local output.** The fact for item 8 (passwords, keys and
   identifiers in these records) has not arrived, so the pack cannot rule them out. Local output shows these bytes
   with the kit's marker and their place and length. `reveal_hidden` shows them as in H11.4. The raw image and the
   round trip of H9.6 do not change. The shown member entries of node 35 are decoded bytes and stay visible. The bytes
   after the last counted entry are undecoded, and so are the bytes of these nodes that no whole record holds. Rejected: a new span in H11.1. A span would be a claim about a fact
   that we do not have. These ranges are computed from the declared fields, so they are not in the list `hidden_ranges`.
3. **Zone link by physical index.** Node 36 and node 35 are paired by the same physical index (unconfirmed, marked
   in every zone). Member i is read from entry 2i-1 (its first stored copy). A copy at entry 2i that differs is marked.
   The count of node 36 is authoritative. A count c fits when 14 + 4 x (2c - 1) is at most the record length, so
   448 is the largest count for 3598 bytes.
4. **A value outside its list shows the stored number with the mark `not_known`.** A name that does not decode
   shows hex and the mark `not_decoded` or `control_character`. Bytes after the terminator are kept and marked.
5. **Shared output has no tables.** Tables hold record content. A declared record field in shared output shows its
   place and length only. The declared header fields stay as they are.
6. **Reference declaration.** A reference field declares its target table by the kind, whether it holds a logical
   position or a physical slot, its first number and its values for none. A zone member holds a 1-based logical
   position, first number 1, no value for none.

## Kit gaps (generic words)

- The dictionary cannot declare a repeated entry of a record where another record states the number of entries.
  The member entries of node 35 are declared in the layout module only.
- The dictionary has no declaration of a reference from a field to a table that is chosen by the value of a sibling
  field. The reference is declared in the layout module only.
- The dictionary has no enum list of the pack in a file that this change may add, so the value list of the kind field
  is a `range` in the dictionary and the named values are in the code table. The kit's records do not have a
  per-layout scope, so the record keys carry the layout name.

## Open facts (bytes stay unknown)

- All channel fields except the name: frequencies, tones, codes, the contact reference.
- All contact fields except the name: call type, call number, other contact kinds.
- Fields that hold a password, a key or an identifier of the radio in these records (item 8).
- Node 35 at +2, +8, +12, and the bytes after the last counted entry.
- The link between a zone name and its member list (unconfirmed).

## Consequences

- Output of the first family grows by the `tables` member (bounded by the live records, at most 448 members for
  each zone).
- The unknown bytes of the five nodes are not readable in local output without `reveal_hidden`.
