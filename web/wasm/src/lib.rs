//! The wasm module of the page (capability `product-web`): the bytes of one file and the flag `shared` in, the JSON of
//! `hydra show --json` (flag off) or `hydra show --shared --json` (flag on) for those bytes out, or the error object of
//! a refusal.
//!
//! The file facts, the refusal texts and the build of the object are in the product's module `document`, and the user
//! names in its module `names`. This crate includes both by path and holds no copy. The flag `shared` selects the
//! audience; no parameter reveals a hidden value. It opens no device and has no file system access.

#[path = "../../../product/src/document.rs"]
pub mod document;
#[path = "../../../product/src/names.rs"]
pub mod names;

use serde_json::Value;

/// The value for the bytes of one file: the object with exactly the members `file` and `codeplug`, or the error object
/// with exactly the members `code` and `message`. It is the same value as the stdout of `hydra show --json`
/// (`shared` off) or `hydra show --shared --json` (`shared` on).
pub fn show_value(bytes: &[u8], shared: bool) -> Value {
    match document::show(bytes, shared) {
        Ok(object) => object,
        Err(refusal) => refusal.to_json(),
    }
}

/// The text of [`show_value`]: the one JSON text that the page gets.
pub fn show_text(bytes: &[u8], shared: bool) -> String {
    show_value(bytes, shared).to_string()
}

// The generated glue of wasm-bindgen: the only place that allows unsafe code.
#[allow(unsafe_code)]
mod glue {
    use wasm_bindgen::prelude::wasm_bindgen;

    /// The one function of the module: the JSON text for the bytes of one file and one audience.
    #[wasm_bindgen]
    pub fn show(bytes: &[u8], shared: bool) -> String {
        super::show_text(bytes, shared)
    }
}
