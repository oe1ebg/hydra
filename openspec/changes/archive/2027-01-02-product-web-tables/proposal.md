## Why

The page shows the shared view only, and shows no decoded table. The owner wants the page to show the channels, contacts
and zones of the chosen file. The local view holds them, so the page starts in the local view. One switch, "For another
person", shows the shared view of today. Issue 71.

## What Changes

- The wasm function `show` takes the bytes and one flag `shared`. The flag off gives the value of `hydra show --json`,
  the flag on the value of `hydra show --shared --json`. The product module `document` builds both.
- The page has a product view, Tables, that shows each table of the local document as one HTML table. It walks the
  document and holds no list of names.
- The page has one switch and a private line for the local view. Hidden values stay hidden in both views.
- Removed: H14.7 (its ID is never used again). New: H14.39 to H14.42. Changed: H14.4, H14.8, H14.9, H14.12, H14.17,
  H14.24. Unchanged and still held: H14.6, H14.11, H14.36.
- The README section "Web app", the Purpose of the spec and row 14 of `openspec/project.md` lose the words "shared view
  only".

## Out of scope

- A write path, an edit control, a device access, a way to reveal a hidden value.
- A change of the pack, of `hydra show` or of a workflow.
- Tests in a real browser, on the Pages site and with thousands of rows, and a test with a screen reader.

## Kit layers

The page uses the views Overview and FindingsTable of `rigpack-ui`, as before. The kit at v0.3.0 has no read-only table
view, so the product has its own (design.md). The PR reports this gap in generic kit words.
