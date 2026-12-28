## Why

The tables of a first-family image are decoded (capability `codeplug-tables`), but no command shows them. The owner
cannot look at a vendor file or a saved image without writing code. This change adds the read-only file command
`hydra show FILE`. It shows the decoded codeplug as text or as JSON. It reads a file only: no radio, no frame.

## What Changes

- `product-cli`: new requirements H13.7 to H13.18 for the extension `show`: its arguments, the file checks, the
  text and the JSON, the audience, the hidden ranges, the escaping, the errors and the exit codes. H13.1, H13.4 and
  H13.5 change so that they name `show` or apply to `radio-info` only. The purpose names the file command.
- `secret-data`: H11.6 gets one render option, `hide_unknown_content`, off by default. With it on, local output shows
  each unknown-bytes entry by place and length only. `show` always sets it.
- The pack renders the same document as before when the option is off.
- New synthetic images in `conformance/directory/` in the image variant that the vendor file reader knows (three
  modules), and a test file for `show`.
- README gets the `show` usage.

## Out of scope

- Any option that reveals hidden values. A later change needs the owner's decision for it.
- A write path, a radio session and an MCP tool for `show`.
- Any change of the kit. The kit stays empty and H13.3 is unchanged.
- A new dependency.

## Kit layers used

- `rigpack-cli`: `Extension`, `CommandSpec`, `ArgSpec`, `Call` and the global `--json`.
- `rigpack-codec`: the redaction marker, to find it in a document.
- No gap in the kit is found by this change.

## Impact

- No safety path and no protected path is touched. The pack gets no I/O: the file read is in the product.
- The pack's `Options` gets a field, so a struct literal of the options in a test names it.
