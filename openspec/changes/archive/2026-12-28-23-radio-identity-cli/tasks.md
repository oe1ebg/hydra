## 1. Pack

- [x] 1.1 Add the module `identity` with the machine, the model text, the family patterns, the model status and the public `identify` function (H5.1 to H5.9).
- [x] 1.2 Add the private `DriverPack` on the gate type with the identify machine (H5.3, H5.4).
- [x] 1.3 Add `rigpack-spec` to the pack and `rigpack-cli` to the workspace (H13.1).

## 2. Program

- [x] 2.1 Add the workspace member `product` with the binary `hydra`, the empty kit, no radio and the extension `radio-info` (H13.1 to H13.3).
- [x] 2.2 Add the text and JSON output, the error report and the exit codes (H13.4, H13.5).

## 3. Tests

- [x] 3.1 Test the frames, the answer failures and the stale and extra bytes with the fake USB (H5.1, H5.2, H4.7).
- [x] 3.2 Test the model text, the result, the family and the model status (H5.5 to H5.8).
- [x] 3.3 Test that no private value reaches a result, an output or an error text (H5.9).
- [x] 3.4 Test the DriverPack and the refusal of the other machines (H5.3, H5.4).
- [x] 3.5 Test the devices that the opener refuses (H13.6).
- [x] 3.6 Test the program: help, version, usage errors, no MCP tool, no built-in radio access, output and exit codes (H13.1 to H13.5).
- [x] 3.7 Run the existing tests of H2.7, H4.1, H4.5 and H4.6 unchanged (H4.1, H4.5).

## 4. Records

- [x] 4.1 Add the README usage section.
- [x] 4.2 Run `just spec-validate`.
- [x] 4.3 Run `just ci`.
