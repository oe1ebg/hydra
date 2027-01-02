## Why

The example button of the page has three defects. A file that a user chooses while the example loads is replaced by the example. The example notice can show over a chosen file. A failed show of the example shows the notice and the failure text together.

## What Changes

- Each press and each file choice starts a new generation. A result of an older generation is dropped.
- The page sets the example state only after the update of the example bytes has succeeded.
- H14.47 states these rules and lists four new page tests. H14.8 gets the words "and nothing else" back.

## Out of scope

- H14.45 and H14.46, and anything under `tools/`.

## Layers of rigpack

None.
