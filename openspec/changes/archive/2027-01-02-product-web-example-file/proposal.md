## Why

A visitor of the page has no file at hand to see what the page shows. One button shows a generated example file.

## What Changes

- The page gets the button `Show an example file`. A press loads the synthetic conformance sample and shows it as a chosen file.
- The sample is a build-time asset of the page, referenced from the conformance folder. The tree gets no second copy.
- The page shows a notice while the example is shown.
- H14.8 lists the button as a control. The test of H14.11 asserts exactly this one button. The words of H14.11 stay.
- The CI script checks that the built page holds the sample once.

## Out of scope

- Any change under `product/`, the Pages scripts and `tools/check_web_build.py`.
- A second example file.

## Layers of rigpack

None. The page uses the same `show` function and views as for a chosen file.
