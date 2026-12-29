## 1. Pack

- [x] 1.1 Add the unpacker `unpack` (H6.5).
- [x] 1.2 Add the module `read`: hooks, identity of the stream, checks and `read_codeplug` (H6.1, H6.2, H6.6, H6.7).
- [x] 1.3 Give the private DriverPack the prepared machine, the session and the read allowance (H5.3, H5.4, H4.3).
- [x] 1.4 Move the declaration to schema 1.3.0 with the connect step and the discard window (H3.2, H3.8, H6.3).

## 2. Program

- [x] 2.1 Add the command `radio-read` with the flags, the files, the interrupt and the output (H13.19, H13.20, H6.8 to H6.10).

## 3. Tests

- [x] 3.1 Test the unpacker with the synthetic streams, each cut, the changed bytes and the 4.5 MB image (H6.5).
- [x] 3.2 Test the frames, the block addresses, the failures, the connect step and the interrupt (H6.2 to H6.4, H6.9).
- [x] 3.3 Test the start rule, the product id and the image checks (H6.1, H6.6, H6.7, H4.6).
- [x] 3.4 Test the command: files, output, usage errors, exit codes, no MCP tool (H6.8, H6.10, H13.19, H13.20).
- [x] 3.5 Run the existing tests of H4.1, H4.2, H4.4, H4.5 and H4.8 unchanged.

## 4. Records

- [x] 4.1 Add the stream generator and its comparison to `tools/ci.sh` (H6.11).
- [x] 4.2 Add the README usage section.
- [x] 4.3 Run `just spec-validate`.
