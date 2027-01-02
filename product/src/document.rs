//! The document of `show` for the bytes of one file (capability `product-cli`, H13.7 to H13.18, and `product-web`).
//!
//! This module holds the file facts, the refusal texts and the build of the object `{file, codeplug}`. It has no file
//! system access and no dependency on the kit's command line, so the wasm crate of the page includes it by path and
//! `show` uses it too. The object never reveals a hidden range, and it shows the unknown bytes by place and length
//! only. The module needs the module `names` at the root of the crate that includes it.

use serde_json::{json, Map, Value};

use crate::names;
use hydra_pack::file::{parse, FileError, HeaderValue, VendorFile};
use hydra_pack::secret::render::{header_text, render, Audience, Options};

/// The largest file that `show` and the page read: 64 MiB.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// The code of a file that is missing or cannot be read.
pub const CODE_NOT_READ: &str = "file_not_read";
/// The code of a path that is not a regular file.
pub const CODE_NOT_REGULAR: &str = "not_a_regular_file";
/// The code of a file over the limit.
pub const CODE_TOO_LARGE: &str = "file_too_large";

/// A refusal: a stable code and a message with no content of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub message: &'static str,
}

impl Refusal {
    /// The error object: exactly the members `code` and `message`.
    pub fn to_json(&self) -> Value {
        json!({"code": self.code, "message": self.message})
    }
}

pub fn refusal_of_file(e: &FileError) -> Refusal {
    Refusal {
        code: e.reason(),
        message: match e {
            FileError::KindNotKnown => "the file is not a vendor file or a saved image",
            FileError::Damaged(_) => "the container is damaged",
            FileError::NotDecrypted => "the body did not decrypt to an image",
            FileError::VariantNotKnown => "the image variant is not known",
            FileError::TooLarge => "the file is too large",
            FileError::TotalSizeTooSmall => "the total size field is too small",
        },
    }
}

pub fn refusal_not_read() -> Refusal {
    Refusal {
        code: CODE_NOT_READ,
        message: "the file cannot be read",
    }
}

pub fn refusal_not_regular() -> Refusal {
    Refusal {
        code: CODE_NOT_REGULAR,
        message: "the path is not a regular file",
    }
}

pub fn refusal_too_large() -> Refusal {
    Refusal {
        code: CODE_TOO_LARGE,
        message: "the file is larger than 64 MiB",
    }
}

/// A header value: its text up to the first zero byte, the count of the bytes after that zero byte, never those bytes.
fn header_value(v: &HeaderValue) -> Value {
    let (text, rest) = header_text(&v.raw);
    json!({"text": text, "rest_length": rest, "status": "unconfirmed"})
}

/// The facts of the file: the kind, the sizes, the container version, the findings, the lengths of the opaque bytes
/// and the three header values (unconfirmed). Never the display name, never the opaque bytes.
pub fn file_facts(file: &VendorFile, file_size: usize) -> Value {
    json!({
        "kind": file.kind.name(),
        "file_size": file_size,
        "image_size": file.image.len(),
        "container_version": file.container.as_ref().map(|c| c.version),
        "findings": file.findings.iter().map(|f| f.name()).collect::<Vec<_>>(),
        "section_a_length": file.container.as_ref().map(|c| c.section_a.len()),
        "section_b_length": file.container.as_ref().map(|c| c.section_b.len()),
        "extra_length": file.extra.len(),
        "model_code": header_value(&file.header.model_code),
        "model_string": header_value(&file.header.model_string),
        "firmware_version": header_value(&file.header.firmware_version),
    })
}

/// Parse and render the bytes of one file for `audience`: the file facts and the document with the user names. The
/// render never reveals a hidden range, and unknown bytes show place and length only.
pub fn facts_and_document(bytes: &[u8], audience: Audience) -> Result<(Value, Value), Refusal> {
    let file = parse(bytes).map_err(|e| refusal_of_file(&e))?;
    let options = Options {
        reveal_hidden: false,
        hide_unknown_content: true,
    };
    let doc = render(&file.image, audience, &options).map_err(|e| Refusal {
        code: e.reason(),
        message: match e.reason() {
            "too_short" => "the image is shorter than its header",
            "not_an_image" => "the image has no directory",
            _ => "the image format is not supported",
        },
    })?;
    // the pack's document with the user names; the pack still decides which layouts have tables
    let doc = names::user_codeplug(&doc);
    Ok((file_facts(&file, bytes.len()), doc))
}

/// The object of `hydra show --json`: exactly the members `file` and `codeplug`.
pub fn object_of(facts: Value, doc: Value) -> Value {
    let mut m = Map::new();
    m.insert("file".into(), facts);
    m.insert("codeplug".into(), doc);
    Value::Object(m)
}

/// The object of `hydra show --json` (local view) or `hydra show --shared --json` (shared view) for the bytes of one
/// file, or the refusal. A buffer over [`MAX_FILE_BYTES`] is refused with `file_too_large` in both views. Neither view
/// reveals a hidden range.
pub fn show(bytes: &[u8], shared: bool) -> Result<Value, Refusal> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(refusal_too_large());
    }
    let audience = if shared {
        Audience::Shared
    } else {
        Audience::Local
    };
    let (facts, doc) = facts_and_document(bytes, audience)?;
    Ok(object_of(facts, doc))
}

/// The object of `hydra show --shared --json` for the bytes of one file, or the refusal.
pub fn show_shared(bytes: &[u8]) -> Result<Value, Refusal> {
    show(bytes, true)
}

/// The object of `hydra show --json` (local view) for the bytes of one file, or the refusal.
pub fn show_local(bytes: &[u8]) -> Result<Value, Refusal> {
    show(bytes, false)
}
