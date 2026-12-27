## 1. Code

- [x] 1.1 Add the module `image` with the header, modules, nodes, records, findings and position resolution (H8.1 to H8.9).

## 2. Conformance images

- [x] 2.1 Write the generator in `conformance/directory/` with its own layout model and the MANIFEST (H8.10).
- [x] 2.2 Add its comparison to `tools/ci.sh` and keep the folder out of the vendor-file comparison.

## 3. Tests (synthetic images)

- [x] 3.1 Test the header, the narrow format and the refusals (H8.1).
- [x] 3.2 Test modules and nodes, the sub-node flag, header ids, table order and raw values (H8.2, H8.3).
- [x] 3.3 Test the record length and the empty node (H8.4).
- [x] 3.4 Test live records, k = 0 and the entry slots after k (H8.5).
- [x] 3.5 Test stale, unlisted and empty records and the coverage of every slot (H8.6).
- [x] 3.6 Test position resolution (H8.7).
- [x] 3.7 Test each finding kind and the consistent images (H8.8).
- [x] 3.8 Test truncations, byte flips and the absence of I/O (H8.9).
- [x] 3.9 Test the record limit, cut record data and the raw data of a faulty node (H8.8).
- [x] 3.10 Test that the images are synthetic and that CI compares the folder (H8.10).

## 4. Checks

- [x] 4.1 Run `just spec-validate`.
- [x] 4.2 Run `just ci`.
