## 1. Declaration

- [x] 1.1 Add `rigpack-io` (feature `usb`) and `rigpack-proto` at the pinned kit commit.
- [x] 1.2 Declare vendor id 0x238B and the rows for 0x0A11 and 0x0A12 in the protocol declaration (H2.1).
- [x] 1.3 Load the spec and build the kit's opener from the declaration (H2.2).

## 2. Tests (synthetic ids and layouts, kit fake USB)

- [x] 2.1 Test the loaded settings, the two rows and the marks (H2.1).
- [x] 2.2 Test the open of both layouts: claim and endpoints, no transfer (H2.2).
- [x] 2.3 Test an unlisted product id (H2.3).
- [x] 2.4 Test the loader-mode ids (H2.4).
- [x] 2.5 Test the composite device: interface 5 only, and refusal without its endpoints (H2.5).
- [x] 2.6 Test layout mismatches (H2.6).
- [x] 2.7 Test that the pack sends nothing of its own and adds no allowlist entry (H2.7).

## 3. Checks

- [x] 3.1 Run `just spec-validate`.
- [x] 3.2 Run `just ci`.
