## Why

A user who has only a codeplug file must install the program before `hydra show` can show it. The kit has a browser
binding and JS packages, and hydra does not use them. Issue 54 asks for a page on GitHub Pages that shows a file in the
browser.

## What Changes

- New capability 14 `product-web` (stage 1, H14.1 to H14.14) with a page that shows a vendor file or a saved image in the
  shared view, with the views Overview and FindingsTable of the kit's `rigpack-ui`.
- The pack builds for `wasm32-unknown-unknown`: the pack's normal dependency on the kit IO crate loses the feature `usb`,
  and the system opener moves from the pack to the product (H14.1, H14.2). H13.2 changes its words for this.
- The file facts, the refusal texts and the build of the `show` object move to the product module `document`. `show` and a
  new wasm crate (`web/wasm`) share it (H14.3, H14.4).
- A page (`web/app`) with a small product adapter that maps the object to what the views take (H14.6, H14.10).
- A Pages workflow with the official Pages actions at full commit SHAs (H14.12).
- `tools/ci.sh` builds and checks the wasm target, the wasm package and the page (H14.1, H14.11).
- One more synthetic container file, under the second extension of vendor files (H14.14).
- README section "Web app" (H14.13).

## Out of scope

- Identify and read from a radio in the browser (WebUSB).
- A view of secret or private values. The page has only the shared view.
- A decoded table. The shared document has none.
- An editor, a write path, a desktop app, a pull-request check workflow.
- A change of the kit. Seven gaps of the kit are closed in the product (H14.10).

## rigpack layers

- The crates `rigpack-codec`, `rigpack-io` (without `usb` in the pack and the wasm crate), `rigpack-cli` and
  `rigpack-proto` as before.
- The JS packages `rigpack-ui` (the views Overview and FindingsTable, and the logic functions) and `rigpack-js` (types
  only), at the kit commit of the workspace manifest.
- Not used: the kit's wasm binding (`rigpack-wasm`), the kit session, every kit shell.

## Capabilities

### New Capabilities

- `product-web`: the page, its wasm module, the build and the deployment.

### Modified Capabilities

- `product-cli`: H13.2 names the kit's opener, built from the pack's USB declaration, not the pack's opener.
