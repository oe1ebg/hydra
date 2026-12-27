## 1. Code

- [x] 1.1 Add the module `layout`: declarations, decision, findings, short records, unknown bytes (H9.1 to H9.7).
- [x] 1.2 Declare the four layouts and the header range in `spec/fields.json` (H9.1, H11.1).
- [x] 1.3 Add the module `secret`: declarations, range computation, rendering with the kit's marker (H11.1 to H11.7).

## 2. Conformance images

- [x] 2.1 Extend the generator of `conformance/directory/` with the layout and secret images and their MANIFEST lines (H9.8).

## 3. Tests (synthetic images)

- [x] 3.1 Test the declarations and their statuses (H9.1).
- [x] 3.2 Test the decision, the mixtures, independence of model, size and counts, and damaged directories (H9.2).
- [x] 3.3 Test `layout_not_known` and `layout_variant` (H9.3, H9.4).
- [x] 3.4 Test absent fields and unknown bytes without loss (H9.5, H9.6).
- [x] 3.5 Test the declared list and the computed ranges, also for a layout that is not known and for cut data (H11.1, H11.2).
- [x] 3.6 Test default hiding, `reveal_hidden` and shared output with a planted pattern (H11.3, H11.4, H11.5).
- [x] 3.7 Test unknown bytes in local output, the unchanged image and the absence of I/O and panics (H11.6, H11.7, H9.7).

## 4. Checks

- [x] 4.1 Run `just spec-validate`.
- [x] 4.2 Run `just ci`.
