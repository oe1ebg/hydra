## 1. Code

- [x] 1.1 Add the cipher with round count and key as parameters (H7.4).
- [x] 1.2 Add detection, container parse and rebuild, the image check and the header values (H7.1 to H7.3, H7.5 to H7.10).
- [x] 1.3 Implement the kit's `Format` on byte buffers (H7.11).

## 2. Conformance files

- [x] 2.1 Write the generator with its own reduced-round cipher and synthetic keys.
- [x] 2.2 Generate the files and the MANIFEST. Add the generator check to `tools/ci.sh`.

## 3. Tests (synthetic files)

- [x] 3.1 Test the kinds and the container fields (H7.1, H7.2).
- [x] 3.2 Test decryption, the tail bytes, the constant and the single copy of the key value (H7.3).
- [x] 3.3 Test the FIPS-197 vector and the 4-round inverse (H7.4).
- [x] 3.4 Test unknown, empty and short buffers, damage, and truncations and byte flips (H7.5, H7.6).
- [x] 3.5 Test the findings (H7.7).
- [x] 3.6 Test the image check and the header values (H7.8, H7.9).
- [x] 3.7 Test parse then build and the changed length (H7.10).
- [x] 3.8 Test the format and the absence of I/O (H7.11).

## 4. Checks

- [x] 4.1 Run `just spec-validate`.
- [x] 4.2 Run `just ci`.
