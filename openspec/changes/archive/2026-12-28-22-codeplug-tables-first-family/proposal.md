## Why

The pack names the layout of an image and hides the secret ranges, but it decodes no field. The first
goal of hydra is one read of a real radio through the kit. For that, the owner needs to see the channels,
contacts and zones of an image as tables. This change decodes the names of the first family and the zone
members, and nothing else, because no other field fact has arrived.

## What Changes

- New capability `codeplug-tables` (capability 10, layout `first_family` only). Local output gets a member
  `tables` with `digital_channels` (node 38), `analog_channels` (node 39), `contacts` (node 704) and `zones`
  (node 36 with node 35). Each entry has its logical position, its physical index and its decoded fields, each
  with its status.
- The pack declares the fields of the five nodes once, in `records` and `fields` of `spec/fields.json`, with a
  code table that a test compares. The repeated member entries of node 35 and the references are declared in the
  layout module (kit gap, see the design).
- A zone member is a reference into the digital or the analog table. It shows its target or its stored number with
  a mark. Nothing is guessed.
- Local output hides the bytes with no known meaning in the records of the five nodes with the kit's marker
  (owner's decision of 2026-12-27). The decoded fields stay visible.
- Shared output has no `tables` member and shows no content of a declared record field.
- H9.5, H9.6, H11.5 and H11.6 change (delta specs).
- The generator of `conformance/directory/` makes five new images and their expected tables.

## Out of scope

- Every channel field except the name, every contact field except the name, the other contact kinds, frequencies,
  tones and codes. The facts have not arrived. These bytes stay unknown.
- Passwords, keys and identifiers in these records: no new span for H11.1. The undecoded bytes are hidden instead.
- Scan lists, settings pages, the command line and every write path.
- The older family, variants A and B and an unknown layout: their documents do not change.

## Kit layers used

`spec/fields.json` records and fields (dictionary), the redaction marker, and the hex helper of the kit's walker.
Kit gaps are in the design. They are not tasks here.
