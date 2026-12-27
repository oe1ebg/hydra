## Context

The owner approved the plan on 2026-12-27 and decided the open points: the option name, the hidden nodes, node 161
as a whole node, the radio id, and the handling of an unknown layout.

## Decisions

1. **Layout from the directory only.** The record length is the data length divided by the record count. A layout
   matches when its five deciding nodes are present with exactly the declared lengths, and the contacts node of the
   other family is absent. The model code, the model string, the image size and the record counts are never used.
   A node without a defined record length counts as absent. A node id that appears with two lengths does not match.
2. **Findings, not refusals.** `layout_not_known` and `layout_variant` are findings of the layout decision. They
   are separate from the findings of the directory, so the directory listing does not change.
3. **Prefix rule for short records.** A field that does not fit entirely into the record is absent. The fields that
   fit keep their offsets. This holds for the channel nodes 38 and 39 and is unconfirmed.
4. **Ranges computed by the pack.** Whole-node ranges apply in every layout. A span applies in the layouts it is
   declared for, when the data length of the node is at least offset + length. When the layout is not known,
   every node that holds a declared span is hidden as a whole. A range covers only bytes inside the image.
5. **Node 1 and the older-family passwords.** Node 1 is hidden as a whole in every layout. The older family has no
   password span, so its bytes at the first family's password offsets are hidden by the whole-node range only, and
   `reveal_hidden` shows them.
6. **Two audiences.** Local output hides ranges and shows unknown bytes. Shared output hides ranges, also with
   `reveal_hidden`, and shows only place and length of unknown regions, so a secret that is missing from the list
   cannot leak.
7. **Kit documents.** Output uses the kit's marker and `unknown_hex` entries (with `segment` for zero runs). The kit
   cannot express ranges relative to a node, so the pack keeps its own list and computation (see the proposal).
8. **Classes and statuses.** Class and status of each range are the pack's own assignment from the facts of the
   request. A class of unknown meaning is `private`, and its status is unconfirmed.

## Rejected alternatives

- Choosing the layout by model code: it hides what the image says.
- Zero for a field that does not fit: it cannot be told from a field of zero bytes.
- Hiding only listed spans when the layout is not known: a span at an unknown offset can miss the secret.
- Showing unknown bytes in shared output: a secret that is not in the list would leave the machine.

## Consequences

- A new generation needs one new declaration and no change of the decision code.
- The lists are unconfirmed in part. They are marked, and later work can confirm them.
