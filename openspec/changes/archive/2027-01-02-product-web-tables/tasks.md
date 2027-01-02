## 1. Product module and wasm function

- [x] 1.1 `document::show(bytes, shared)` builds the local and the shared object; the wasm function takes the flag (H14.4).
- [x] 1.2 Parity tests for both audiences, the limit, the refusals and the planted patterns (H14.4, H14.6, H14.39).

## 2. Page

- [x] 2.1 The adapter builds the state for both audiences, with the private line and the reason lines (H14.9, H14.17, H14.42).
- [x] 2.2 The Tables view and its tests: position, fields, marks, status, extra table and field, text rule (H14.40, H14.41).
- [x] 2.3 The switch and the page tests: local by default, shared after the switch, the only inputs (H14.8, H14.39, H14.11).

## 3. Checks and text

- [x] 3.1 `tools/check_web_build.py binding` checks the signature with the flag, and its tests (H14.12).
- [x] 3.2 README section "Web app" and its structure test (H14.24).
- [x] 3.3 `just spec-validate`
