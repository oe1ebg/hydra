## Context

The image holds a header, modules, node tables and nodes. The owner decided the node header fields and the
handling of unconfirmed facts on 2026-12-27.

## Decisions

1. **Record length from the image.** It is L divided by N. The model code, the model string and the node id are
   never used. A test compares two images that differ only in the model text.
2. **N is 11 bits.** The sub-node flag is bit 31 of the same dword, so the reader masks N. The flag is returned raw.
3. **Only the first k entries are read.** The slots after them are kept as raw bytes and not checked, because that
   they form a permutation is unconfirmed.
4. **Findings, not refusals.** Only a short image, a missing RCDB and the narrow format refuse. Every other
   inconsistency is a finding, and the reader goes on with the next module or node.
5. **One finding per kind per node for entry faults.** A node with a finding gives the bytes that can be read.
   Records are not given when the record length is not defined or the record data is outside the image.
6. **Module and node ids.** The module id and node id of the tables are the ids of the listing. A header id that
   differs from the table id is returned, with no finding for a node and a finding for a module.
7. **Independent generator.** The generator has its own model of the layout and writes the expected values into the
   MANIFEST. It shares no code with the pack.

## Rejected alternatives

- A record length table by model: it hides what the image says.
- Reading all N entries: the facts for the slots after k are unconfirmed.
- Refusing an image with a finding: the readable part would be lost.

## Consequences

- Unconfirmed facts stay marked until a second source confirms them.
- Layout generations and field decoding build on this module in later capabilities.
