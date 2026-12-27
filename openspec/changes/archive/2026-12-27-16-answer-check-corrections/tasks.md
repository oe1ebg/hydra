## 1. Answer checks

- [x] 1.1 Refuse an identity answer with an error status before the size check (H3.5).
- [x] 1.2 Give lengths, never bytes, in the debug text of the assembler (H3.9).
- [x] 1.3 Refuse a string answer that does not repeat the index of the request (H3.4).

## 2. Tests

- [x] 2.1 Test the status error of full size (H3.5) and the debug text (H3.9).
- [x] 2.2 Test the eight zero bytes of 0x8205 (H3.4) and the start of the number window after an accepted answer (H3.6).
- [x] 2.3 Show the late answer before the leave answer after a failure and after a complete read (H4.7).
- [x] 2.4 Show extra bytes in the kit's prepared read (H3.3).
- [x] 2.5 Test the indexes 0, 4 and 9, a late answer to another index and a wrong upper byte, with answers of the independent generator (H3.4, H3.10).

## 3. Kit gaps

- [x] 3.1 Record the four gaps and their condition in the design and in the specs (H3.3, H3.5, H4.6, H4.7).
- [x] 3.2 Manual check, done in the review with the kit's driver and its fake USB: the frames that the identify step admits for 0x0A12 (H4.6) and the error text that the kit shows (H3.5, H4.7).

## 4. Checks

- [x] 4.1 Run `just spec-validate`.
- [x] 4.2 Run `just ci`.
