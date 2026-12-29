## 1. Texts

- [x] 1.1 Give each stream fact its source kind in the Purpose of `codeplug-read` and in the design (H6.6, H6.10, H6.13).
- [x] 1.2 Write the three rules back into H4.6 and H4.7, and fix the Tests lines (H4.6, H4.7, H6.1, H5.4).
- [x] 1.3 Add the hash exception to H6.18 and the kept-file rules to H6.14 and H6.15.
- [x] 1.4 Correct the code comment of the private folder in `product/src/read.rs` (H6.14).
- [x] 1.5 Correct the answer error comment in `packs/hytera/src/proto/answer.rs` (H6.7). This file is a safety path.

## 2. Code

- [x] 2.1 Check the parent folder of OUT before the first open (H6.15).
- [x] 2.2 Name a partial OUT that cannot be removed (H6.15).
- [x] 2.3 Give mode 0600 to the kept files after the driver returns, and warn for a readable backup folder (H6.14).
- [x] 2.4 Add the sidecar path to the image error, for the mode of the kept sidecar (H6.14).

## 3. Tests

- [x] 3.1 Test the three rules of H4.6 and H4.7.
- [x] 3.2 Test the size bound hook (H6.5).
- [x] 3.3 Test the parent folder checks, the file that appears at OUT, the partial write and the partial file that stays (H6.15).
- [x] 3.4 Test the mode of the private folder, the mode of the kept files and the warnings (H6.14).
- [x] 3.5 Test the stream length field warning and the kept stream path in each error (H6.11, H6.12, H6.15).
- [x] 3.6 Test the old bytes behind an empty packet, the planted values and the hash exception (H6.6, H6.18).
- [x] 3.7 Add the stream with a distance over the dictionary to the generator and test the distance error (H6.10, H6.19).
- [x] 3.8 Run `just spec-validate`.
