## 1. Browser build

- [x] 1.1 Remove the feature `usb` from the pack's normal dependency, move the opener to the product (H14.1, H14.2).
- [x] 1.2 Add the target to `rust-toolchain.toml` and the two `cargo check` steps to `tools/ci.sh` (H14.1).

## 2. Shared module and wasm crate

- [x] 2.1 Move the file facts, the refusal texts and the build of the object to `product/src/document.rs` (H14.3).
- [x] 2.2 Add `web/wasm` with the one function and the native function; test the same value as `show --shared --json`,
  the refusals, the limit, the hidden values and the source (H14.3, H14.4, H14.5).
- [x] 2.3 Add the synthetic container with the second extension to the generator (H14.14).

## 3. Page

- [x] 3.1 Add `web/app` with the adapter, the page, the Content-Security-Policy and the pinned packages (H14.6, H14.8, H14.9, H14.10).
- [x] 3.2 Test the adapter and the page, with the built wasm module (H14.6, H14.7, H14.10).
- [x] 3.3 Add `tools/check_web_build.py` and its test: built files, binding, pin (H14.7, H14.8, H14.9).

## 4. Deployment and texts

- [x] 4.1 Add the Pages workflow, `tools/check_pages_workflow.py` and its test (H14.12).
- [x] 4.2 Add the web steps to `tools/ci.sh` and the recipe `web-build` to the Justfile (H14.11).
- [x] 4.3 Add the README section (H14.13).
- [x] 4.4 `just spec-validate`
