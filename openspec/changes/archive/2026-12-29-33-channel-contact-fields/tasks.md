## 1. Code

- [x] 1.1 Declare the fields, masks and presentation kinds in the module `layout` (H10.1, H10.14).
- [x] 1.2 Declare the fields in `spec/fields.json` (H10.1).
- [x] 1.3 Decode numbers, frequencies, tones, references, revert channels and phone numbers in `tables` (H10.6, H10.8, H10.15 to H10.19).
- [x] 1.4 Report unknown bits and hide them in `secret::render` (H9.6, H10.10, H11.6).
- [x] 1.5 Count each byte once in `show` (H13.13).

## 2. Conformance images

- [x] 2.1 Extend the generator with three samples and the expected tables (H10.13).

## 3. Tests (synthetic images)

- [x] 3.1 Test the dictionary against the code table, and the places of the rows (H10.1).
- [x] 3.2 Test bit fields (H10.14) and the round trip of fields, unknown bits and unknown bytes (H9.6).
- [x] 3.3 Test the hiding of unknown bits and phone digits (H10.10, H11.6).
- [x] 3.4 Test numbers, frequencies, tones, references, revert channels and phone numbers (H10.6, H10.15 to H10.19).
- [x] 3.5 Test the transmit contact (H10.8).
- [x] 3.6 Test shared output and damaged samples (H10.11, H10.12).
- [x] 3.7 Test the text of `show` (H13.13).

## 4. Checks

- [x] 4.1 Run `just spec-validate`.
