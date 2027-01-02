## Why

The page tables change (issue 71, PR 72) has four defects that the owner found on review: the intro and the private line
name a command flag, not the switch of the page; the hidden-value tests do not prove that a planted value stays hidden;
no page test covers a file whose layout is not known; and texts that the page copies from the product are not pinned to
the product.

## What Changes

- The intro paragraph fits the chosen view and names the switch "For another person". The private line is the stderr line
  of a local `show` with the flag replaced by the name of the switch (new H14.43, changed H14.42).
- The wasm test and the page test plant a known pattern in memory into a hidden range of a synthetic image, assert that
  it is in the input, and assert that it is in no output of either view. A control with the hidden marker off finds it
  (changed H14.39).
- A page test for a file of an unknown layout, in both views (changed H14.9).
- Every text that the adapter copies from the product, and the hex-key rule, is compared with the product's own value by
  a test (new H14.44). `is_hex_key` of the product is public for this test; its body does not change.

## Out of scope

- A change of any text of the product, of `LOCAL_NOTICE`, of H13.16 or of the pack. No new fixture file.
- A browser test. The wasm function keeps its two parameters.
