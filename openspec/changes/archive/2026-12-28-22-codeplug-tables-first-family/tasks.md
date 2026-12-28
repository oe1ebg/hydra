## 1. Code

- [x] 1.1 Declare the fields, the member entries and the reference in the module `layout` (H10.1, H10.8).
- [x] 1.2 Declare the records and fields in `spec/fields.json` (H10.1).
- [x] 1.3 Add the module `tables`: names, values, tables, zones, references, hidden fields, undecoded ranges (H10.3 to H10.10).
- [x] 1.4 Change `secret::render`: the member `tables`, record field values, no content of declared record fields in shared output (H10.3, H10.11).

## 2. Conformance images

- [x] 2.1 Extend the generator of `conformance/directory/` with five first-family images and the expected tables (H10.13).

## 3. Tests (synthetic images)

- [x] 3.1 Test the declarations against the code table (H10.1).
- [x] 3.2 Test that other layouts have no tables and no fields (H10.2).
- [x] 3.3 Test the tables against the MANIFEST and the other members (H10.3).
- [x] 3.4 Test live order, stale records, k = 0 and an absent node (H10.4).
- [x] 3.5 Test names, marks and control characters (H10.5).
- [x] 3.6 Test values outside their list (H10.6).
- [x] 3.7 Test zones: no member, 448 members, larger count, differing counts and copies, absent list (H10.7).
- [x] 3.8 Test references that resolve and that do not (H10.8).
- [x] 3.9 Test hidden names and reveal (H10.9).
- [x] 3.10 Test the hidden undecoded bytes and their reveal (H10.10).
- [x] 3.11 Test shared output (H10.11, H11.5).
- [x] 3.12 Test damaged images, debug output and the absence of I/O (H10.12).
- [x] 3.13 Test the round trip of fields and unknown bytes (H9.6) and the generator (H10.13).

## 4. Checks

- [x] 4.1 Run `just spec-validate`.
- [x] 4.2 Run `just ci`.
