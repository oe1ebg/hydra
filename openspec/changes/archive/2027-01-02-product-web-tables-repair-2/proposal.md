## Why

The first repair of the page tables change (issue 71, PR 72) cut words from H14.9 and H14.39 and weakened both
requirements. It also cut the page test for planted patterns from three images to one. The hex-key test rebuilt the
adapter's rule from quoted texts of its source.

## What Changes

- H14.39 and H14.9 get back every word that the first repair removed. The planted-range control of the first repair stays.
- The page test for planted patterns runs over three images again, each with the pattern written into a hidden range, each with its control.
- The adapter exports `isHexKey`, with no other change. A synthetic table of probe keys (`web/app/tests/hex-key-probes.json`)
  joins the product and the adapter: a Rust test checks it against the product, an adapter test checks it against the
  exported function (H14.44).

## Restored words

- H14.39: `exactly one switch`, `labelled`, `and SHALL have`, `that selects the shared view`, `Secret and private values`,
  `the radio ID among them`, `SHALL stay hidden`, `capability`, and in the scenario `planted patterns in hidden ranges and unknown bytes`,
  `in either audience`, `in the value or in the page as text, hex or base64`.
- H14.9: `the size`, `the file facts`, `the layout`, `the audience`, `When the document has no tables`, `for that audience`,
  `one line for each unknown-bytes entry with its place and length and no content`.

## Out of scope

- Any change under `product/`. The archived folder of the first repair stays as it is.
