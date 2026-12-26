//! The kit's `Format` for vendor files. It works on byte buffers only.

use rigpack_codec::{Detected, Error, Format, Parsed, Result};

use super::{
    build, detect_kind, has_magic, has_marker, parse, FileError, Finding, HeaderValue, FIXED_KEY,
};

/// The key of the format.
pub const FORMAT_KEY: &str = "vendor-file";

/// The vendor file format of the pack. A protected container is read and built with [`FIXED_KEY`].
#[derive(Debug, Default, Clone, Copy)]
pub struct VendorFileFormat;

fn to_error(e: FileError) -> Error {
    match e {
        FileError::KindNotKnown => Error::UnknownFormat(e.to_string()),
        _ => Error::parse(e.offset(), FORMAT_KEY, e.to_string()),
    }
}

fn note_of(f: &Finding) -> String {
    match f {
        Finding::UnknownVersion(v) => format!("container version {v} is not 2"),
        Finding::TotalSizeMismatch { field, actual } => {
            format!("total size field {field} is not the file size {actual}")
        }
        Finding::ExtraBytes { length } => format!("{length} bytes after the body"),
    }
}

fn put(d: &mut Detected, name: &str, v: &HeaderValue) {
    if let Some(t) = &v.text {
        d.attributes.insert(name.to_owned(), t.clone());
    }
}

impl Format for VendorFileFormat {
    fn key(&self) -> &'static str {
        FORMAT_KEY
    }

    fn detect(&self, bytes: &[u8]) -> Option<Detected> {
        if !(has_marker(bytes) || has_magic(bytes)) {
            return None;
        }
        // A damaged container is still of this format: parse says what is wrong.
        let layout = detect_kind(bytes).map_or("container", |k| k.name());
        Some(Detected::new(FORMAT_KEY, layout, "hytera", bytes.len()))
    }

    fn parse(&self, mut detected: Detected, bytes: &[u8]) -> Result<Parsed> {
        let file = parse(bytes).map_err(to_error)?;
        detected.layout = file.kind.name().to_owned();
        if let Some(c) = &file.container {
            detected
                .attributes
                .insert("container_version".into(), c.version.to_string());
        }
        put(&mut detected, "model_code", &file.header.model_code);
        put(&mut detected, "model_string", &file.header.model_string);
        put(
            &mut detected,
            "firmware_version",
            &file.header.firmware_version,
        );
        put(&mut detected, "display_name", &file.header.display_name);
        detected.notes.extend(file.findings.iter().map(note_of));
        Ok(Parsed::new(detected, bytes.to_vec()))
    }

    fn build(&self, parsed: &Parsed) -> Result<Vec<u8>> {
        let file = parse(parsed.bytes()).map_err(to_error)?;
        debug_assert_eq!(FIXED_KEY.len(), 16);
        build(&file).map_err(to_error)
    }
}
