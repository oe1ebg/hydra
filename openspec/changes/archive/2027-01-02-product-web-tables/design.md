## Context

H14.7 said that the page has the shared view only, and H14.8 said that the page does not use a product view that walks
the document. The owner wants the tables on the page. The kit at v0.3.0 has no read-only table view: its table views are
made for a kit session that edits.

## Decision

- On 2027-01-02 the owner allowed a product view for the tables. The product has its own read-only view, `Tables`, that
  walks the document. It holds no list of table, field or node names.
- The page starts in the local view. One checkbox, "For another person", selects the shared view. It is the smallest
  control. The bytes stay in memory, so the switch calls `show` again with the other flag.
- `show(bytes, shared)` stays the only exported function. The product module `document` builds the local object next to
  the shared one. The flags of the render (`reveal_hidden` off, `hide_unknown_content` on) do not depend on the audience.
- A hidden value shows as `[hidden]` and a hex value as `[hex, N bytes]`, as in the text of `show`. The private line is
  the stderr line of a local `show`.
- H14.7 is removed and H14.39 replaces it. The ID H14.7 is never used again.

## Rejected alternatives

- A kit table view or the kit shell: it offers edit controls and the Read entry, and the kit has no read-only table view.
- Two wasm functions, one for each audience: H14.12 allows one exported function.
- A parameter that reveals hidden values in the local view: no parameter may reveal a hidden value.
- A fixed column list for each known table: the view would need a change for every table that the pack adds.

## Consequences

- The local view shows names and contacts. The page says so with the private line. The file stays in the browser.
- A table that the pack adds shows with no change to the view.
- A very long table makes a long page. Virtual rows are out of scope.
