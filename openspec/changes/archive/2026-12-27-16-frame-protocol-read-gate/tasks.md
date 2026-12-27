## 1. Declaration and module

- [x] 1.1 Move `protocol.json` to schema 1.1.0 with the real framings, steps, sequences, allowlists, bound, deny entries and `prepared_read` members (H3.2, H3.8, H4.1 to H4.7).
- [x] 1.2 Add the module `proto` with both layers, the answer checks, the packet-number window and the gate refinement (H3.1 to H3.9, H4.1 to H4.6).

## 2. Synthetic data

- [x] 2.1 Write the generator in `conformance/frames/` and compare it in `tools/ci.sh` (H3.10).
- [x] 2.2 Add the fake radio and the transcript loader in `packs/hytera/tests/support/` (H3.10).

## 3. Tests

- [x] 3.1 Test the layers, checksums and transcripts (H3.1, H3.2).
- [x] 3.2 Test assembly, checks, error answers, numbers and lengths (H3.3 to H3.7, H3.9).
- [x] 3.3 Test timeouts, retry and the declaration (H3.8, H4.7).
- [x] 3.4 Test the allowlist, the sweeps, the bound and the deny entries (H4.1 to H4.4, H4.8).
- [x] 3.5 Test no write path, product id 0x0A12 and the replaced H2.7 test (H4.5, H4.6, H2.7).

## 4. Checks

- [x] 4.1 Run `just spec-validate`.
- [x] 4.2 Run `just ci`.
