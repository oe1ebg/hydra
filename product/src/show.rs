//! The subcommand `show` (capability `product-cli`, H13.7 to H13.18): the decoded codeplug of a vendor file or a saved
//! image, as text or as one JSON object.
//!
//! `show` opens the file for reading only, hands its bytes to the pack's parse and render functions, and prints the
//! document. It holds no list of nodes, offsets or hidden ranges: the text formatter walks the document, so a table or
//! a field that the pack adds later appears with no change here. The output never reveals a hidden range, and it shows
//! the unknown bytes by place and length only.

use std::io::Read;
use std::path::Path;

use rigpack_cli::{ArgSpec, Call, CommandSpec, Extension, ValueType};
use rigpack_codec::secrets::is_marker;
use serde_json::{json, Map, Value};

use crate::names;
use hydra_pack::file::{parse, FileError, HeaderValue, VendorFile};
use hydra_pack::secret::render::{header_text, render, Audience, Options};
use hydra_pack::tables::has_tables;

/// The largest file that `show` reads: 64 MiB.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// The code of a file that is missing or cannot be read.
pub const CODE_NOT_READ: &str = "file_not_read";
/// The code of a path that is not a regular file.
pub const CODE_NOT_REGULAR: &str = "not_a_regular_file";
/// The code of a file over the limit.
pub const CODE_TOO_LARGE: &str = "file_too_large";

static SHOW_SPEC: CommandSpec = CommandSpec {
    name: "show",
    help: "Show the decoded codeplug of a vendor file or a saved image (read-only; hidden values stay hidden)",
    args: &[
        ArgSpec::positional("file", ValueType::Path, "The vendor file or the saved image (FILE)"),
        ArgSpec::flag(
            "shared",
            "Make output for another person: no names, numbers or contacts",
        ),
    ],
    rest: false,
};

/// The subcommand `show`.
pub struct Show;

impl Extension for Show {
    fn command(&self) -> &CommandSpec {
        &SHOW_SPEC
    }

    fn run(&self, call: &mut Call) -> u8 {
        let Some(path) = call.values.one("file").map(str::to_owned) else {
            let _ = writeln!(call.err, "error: no file given");
            return rigpack_cli::NOT_IMPLEMENTED;
        };
        let shared = call.values.flag("shared");
        run_show(call, Path::new(&path), shared)
    }
}

/// A refusal: a stable code and a message with no content of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub message: &'static str,
}

fn refusal_of_file(e: &FileError) -> Refusal {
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

/// The flag of an open that does not wait for a writer (`O_NONBLOCK`), for the Unix targets where the product
/// declares its value. None elsewhere: there the check before the open and the check of the opened file stay.
#[cfg(unix)]
const fn no_wait_flag() -> Option<i32> {
    if cfg!(any(target_os = "linux", target_os = "android")) {
        if cfg!(any(
            target_arch = "mips",
            target_arch = "mips64",
            target_arch = "sparc",
            target_arch = "sparc64"
        )) {
            None
        } else {
            Some(0o4000)
        }
    } else if cfg!(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "dragonfly"
    )) {
        Some(0x4)
    } else {
        None
    }
}

fn refusal_not_read() -> Refusal {
    Refusal {
        code: CODE_NOT_READ,
        message: "the file cannot be read",
    }
}

fn refusal_not_regular() -> Refusal {
    Refusal {
        code: CODE_NOT_REGULAR,
        message: "the path is not a regular file",
    }
}

fn refusal_too_large() -> Refusal {
    Refusal {
        code: CODE_TOO_LARGE,
        message: "the file is larger than 64 MiB",
    }
}

/// Open the path read-only, with an open that does not wait where the target declares the flag, and check the type and
/// the size of what was opened. A pipe that took the place of the file gives `not_a_regular_file` and never blocks.
pub fn open_regular(path: &Path) -> Result<std::fs::File, Refusal> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    if let Some(flag) = no_wait_flag() {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(flag);
    }
    let file = options.open(path).map_err(|_| refusal_not_read())?;
    // the path can change between the check and the open: look at what was opened
    match file.metadata() {
        Ok(m) if m.is_file() => {
            if m.len() > MAX_FILE_BYTES {
                Err(refusal_too_large())
            } else {
                Ok(file)
            }
        }
        Ok(_) => Err(refusal_not_regular()),
        Err(_) => Err(refusal_not_read()),
    }
}

/// Read a regular file of at most [`MAX_FILE_BYTES`], with a read-only open. The type is checked before the open, so
/// a device or a pipe that is in place is never opened; the open does not wait, and the opened file is checked again.
/// No more than the limit plus one byte is read.
pub fn read_file(path: &Path) -> Result<Vec<u8>, Refusal> {
    let meta = std::fs::metadata(path).map_err(|_| refusal_not_read())?;
    if !meta.is_file() {
        return Err(refusal_not_regular());
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(refusal_too_large());
    }
    let file = open_regular(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| refusal_not_read())?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(refusal_too_large());
    }
    Ok(bytes)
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

// ---- the text ---------------------------------------------------------------------------------------------------------

fn is_hex_key(key: &str) -> bool {
    key == "hex" || key.ends_with("_hex") || key == "after_terminator"
}

/// A scalar, the marker, or a short list or object of these, on one line. None when the value needs several lines.
fn inline(key: &str, v: &Value, depth: usize) -> Option<String> {
    match v {
        Value::Null => Some("none".to_owned()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        // every text from the file is quoted, and every character that does not print is escaped
        Value::String(s) if is_hex_key(key) => Some(format!("[hex, {} bytes]", s.len() / 2)),
        Value::String(s) => Some(format!("{s:?}")),
        Value::Object(_) if is_marker(v) => Some("[hidden]".to_owned()),
        Value::Array(a) if depth < 2 => {
            let parts: Option<Vec<String>> = a.iter().map(|x| inline(key, x, depth + 1)).collect();
            parts.map(|p| format!("[{}]", p.join(", ")))
        }
        Value::Object(m) if depth < 2 => {
            let parts: Option<Vec<String>> = m
                .iter()
                .map(|(k, x)| inline(k, x, depth + 1).map(|s| format!("{k}={s}")))
                .collect();
            parts.map(|p| format!("{{{}}}", p.join(" ")))
        }
        _ => None,
    }
}

fn put(out: &mut String, indent: usize, text: &str) {
    for _ in 0..indent {
        out.push(' ');
    }
    out.push_str(text);
    out.push('\n');
}

fn walk_member(out: &mut String, indent: usize, key: &str, v: &Value) {
    match inline(key, v, 0) {
        Some(s) => put(out, indent, &format!("{key}: {s}")),
        None => {
            put(out, indent, &format!("{key}:"));
            walk_body(out, indent + 2, key, v);
        }
    }
}

fn walk_body(out: &mut String, indent: usize, key: &str, v: &Value) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                walk_member(out, indent, k, x);
            }
        }
        Value::Array(a) => {
            for x in a {
                walk_item(out, indent, key, x);
            }
        }
        _ => {}
    }
}

fn walk_item(out: &mut String, indent: usize, key: &str, v: &Value) {
    if let Some(s) = inline(key, v, 0) {
        put(out, indent, &format!("- {s}"));
        return;
    }
    match v {
        Value::Object(m) => {
            let head: Vec<String> = m
                .iter()
                .filter_map(|(k, x)| inline(k, x, 1).map(|s| format!("{k}={s}")))
                .collect();
            put(out, indent, &format!("- {}", head.join(" ")));
            for (k, x) in m {
                if inline(k, x, 1).is_none() {
                    walk_member(out, indent + 2, k, x);
                }
            }
        }
        _ => {
            put(out, indent, "-");
            walk_body(out, indent + 2, key, v);
        }
    }
}

fn unknown_hidden(e: &Value) -> bool {
    e.get("unknown_hex").is_some_and(is_marker)
}

fn num(e: &Value, key: &str) -> usize {
    e.get(key)
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0)
}

/// What a byte of a node is: not counted yet, decoded, unknown (also with only some unknown bits), or hidden. A
/// byte that is both decoded and hidden is hidden, and one with unknown bits is not decoded.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Byte {
    Free,
    Decoded,
    Unknown,
    Hidden,
}

fn mark(bytes: &mut [Byte], offset: usize, length: usize, to: Byte) {
    for b in bytes.iter_mut().skip(offset).take(length) {
        *b = (*b).max(to);
    }
}

/// The counts of the decoded, the unknown and the hidden bytes of a node, summed over its records and its bytes
/// outside them. Each byte counts once, also when several fields share it.
fn node_counts(node: &Value) -> (u64, u64, u64) {
    let mut total = [0u64; 3];
    let mut count = |bytes: &[Byte]| {
        for b in bytes {
            match b {
                Byte::Decoded => total[0] += 1,
                Byte::Unknown => total[1] += 1,
                Byte::Hidden => total[2] += 1,
                Byte::Free => {}
            }
        }
    };
    let entries = |bytes: &mut [Byte], list: Option<&Value>| {
        for e in list.and_then(Value::as_array).into_iter().flatten() {
            let to = if unknown_hidden(e) {
                Byte::Hidden
            } else {
                Byte::Unknown
            };
            mark(bytes, num(e, "offset"), num(e, "length"), to);
        }
    };
    for r in node
        .get("records")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let mut bytes = vec![Byte::Free; num(r, "length")];
        for f in r
            .get("fields")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if f.get("absent").is_some() {
                continue;
            }
            let at = num(f, "offset");
            let width = num(f, "length");
            if f.get("hex").is_some_and(is_marker) {
                mark(&mut bytes, at, width, Byte::Hidden);
                continue;
            }
            // a field with a stored form covers the bytes of that form; a phone number has fewer than its width, and
            // the other bytes are its hidden tail
            let own = match f.get("hex").and_then(Value::as_str) {
                Some(h) => h.len() / 2,
                None => width,
            };
            mark(&mut bytes, at, own, Byte::Decoded);
            let tail = match f.get("tail_hex") {
                Some(t) if is_marker(t) => Byte::Hidden,
                _ => Byte::Unknown,
            };
            mark(&mut bytes, at + own, width.saturating_sub(own), tail);
        }
        entries(&mut bytes, r.get("unknown"));
        for u in r
            .get("unknown_bits")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            mark(&mut bytes, num(u, "offset"), 1, Byte::Unknown);
        }
        count(&bytes);
    }
    if let Some(rest) = node.get("rest").and_then(|r| r.get("unknown")) {
        let end = rest
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| num(e, "offset") + num(e, "length"))
            .max()
            .unwrap_or(0);
        let mut bytes = vec![Byte::Free; end];
        entries(&mut bytes, Some(rest));
        count(&bytes);
    }
    (total[0], total[1], total[2])
}

fn nodes_text(out: &mut String, modules: &Value) {
    let Some(modules) = modules.as_array() else {
        return;
    };
    put(out, 0, "nodes:");
    for m in modules {
        let module = m.get("module").cloned().unwrap_or(Value::Null);
        for n in m
            .get("nodes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let (decoded, unknown, hidden) = node_counts(n);
            let num = |k: &str| inline(k, n.get(k).unwrap_or(&Value::Null), 0).unwrap_or_default();
            put(
                out,
                2,
                &format!(
                    "module {module} node {}: records={} data_length={} decoded={decoded} unknown={unknown} hidden={hidden}",
                    num("node"),
                    num("record_count"),
                    num("data_length"),
                ),
            );
        }
    }
}

fn model_line(label: &str, v: &Value) -> String {
    let text = inline("text", v.get("text").unwrap_or(&Value::Null), 0).unwrap_or_default();
    let rest = v.get("rest_length").and_then(Value::as_u64).unwrap_or(0);
    format!("{label}: {text} (unconfirmed, {rest} bytes after the first zero byte)")
}

/// The text of the file facts and the document. It is built from the two values only.
pub fn text_of(facts: &Value, doc: &Value) -> String {
    let mut out = String::new();
    let get = |k: &str| facts.get(k).unwrap_or(&Value::Null);
    let n = |k: &str| inline(k, get(k), 0).unwrap_or_default();
    put(&mut out, 0, "file:");
    put(
        &mut out,
        2,
        &format!("kind: {:?}", get("kind").as_str().unwrap_or("")),
    );
    put(&mut out, 2, &format!("file size: {}", n("file_size")));
    put(&mut out, 2, &format!("image size: {}", n("image_size")));
    put(
        &mut out,
        2,
        &format!("container version: {}", n("container_version")),
    );
    put(&mut out, 2, &format!("findings: {}", n("findings")));
    let length = |k: &str| match get(k).as_u64() {
        Some(l) => format!("{l} bytes"),
        None => "none".to_owned(),
    };
    put(
        &mut out,
        2,
        &format!("section A: {}", length("section_a_length")),
    );
    put(
        &mut out,
        2,
        &format!("section B: {}", length("section_b_length")),
    );
    put(
        &mut out,
        2,
        &format!("extra bytes: {}", length("extra_length")),
    );
    for (label, key) in [
        ("model code", "model_code"),
        ("model string", "model_string"),
        ("firmware version", "firmware_version"),
    ] {
        put(&mut out, 2, &model_line(label, get(key)));
    }
    put(&mut out, 0, "codeplug:");
    let shared = doc.get("audience").and_then(Value::as_str) == Some("shared");
    if shared {
        put(
            &mut out,
            2,
            "shared output: names, numbers and contacts are left out",
        );
    }
    let Some(map) = doc.as_object() else {
        return out;
    };
    let mut body = String::new();
    for key in ["layout", "audience"] {
        if let Some(v) = map.get(key) {
            walk_member(&mut body, 0, key, v);
        }
    }
    for (k, v) in map {
        match k.as_str() {
            "layout" | "audience" => {}
            "modules" => nodes_text(&mut body, v),
            _ => walk_member(&mut body, 0, k, v),
        }
    }
    if !map.contains_key("tables") {
        put(
            &mut body,
            0,
            match map
                .get("layout")
                .and_then(Value::as_str)
                .and_then(names::layout_of_user_name)
            {
                None => "tables: none (the layout is not known)",
                Some(l) if has_tables(l) && shared => "tables: left out of shared output",
                Some(_) => "tables: none (the layout has no tables)",
            },
        );
    }
    for line in body.lines() {
        put(&mut out, 2, line);
    }
    out
}

// ---- the run ----------------------------------------------------------------------------------------------------------

/// The one line on stderr of a local run.
pub const LOCAL_NOTICE: &str =
    "note: this output is private: it holds names and contacts; --shared makes output for another person";

fn fail(call: &mut Call, path: &Path, r: &Refusal) -> u8 {
    if call.json {
        let _ = writeln!(
            call.out,
            "{}",
            json!({"code": r.code, "message": r.message})
        );
    } else {
        let _ = writeln!(
            call.err,
            "error: {:?}: {} ({})",
            path.to_string_lossy(),
            r.message,
            r.code
        );
    }
    rigpack_cli::FAILED
}

/// Write the result. A closed pipe ends quietly with 0, another failure gives 1.
fn emit(call: &mut Call, text: &str) -> Result<(), u8> {
    let done = call
        .out
        .write_all(text.as_bytes())
        .and_then(|()| call.out.flush());
    match done {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Err(rigpack_cli::OK),
        Err(_) => {
            let _ = writeln!(call.err, "error: the result could not be written");
            Err(rigpack_cli::FAILED)
        }
    }
}

/// Run `show` on the file at `path` for the audience of `shared`.
pub fn run_show(call: &mut Call, path: &Path, shared: bool) -> u8 {
    let bytes = match read_file(path) {
        Ok(b) => b,
        Err(r) => return fail(call, path, &r),
    };
    let file = match parse(&bytes) {
        Ok(f) => f,
        Err(e) => return fail(call, path, &refusal_of_file(&e)),
    };
    let audience = if shared {
        Audience::Shared
    } else {
        Audience::Local
    };
    // never reveals a hidden range; unknown bytes show place and length only
    let options = Options {
        reveal_hidden: false,
        hide_unknown_content: true,
    };
    let doc = match render(&file.image, audience, &options) {
        Ok(d) => d,
        Err(e) => {
            let message = match e.reason() {
                "too_short" => "the image is shorter than its header",
                "not_an_image" => "the image has no directory",
                _ => "the image format is not supported",
            };
            return fail(
                call,
                path,
                &Refusal {
                    code: e.reason(),
                    message,
                },
            );
        }
    };
    // the pack's document with the user names; the pack still decides which layouts have tables
    let doc = names::user_codeplug(&doc);
    let facts = file_facts(&file, bytes.len());
    let text = if call.json {
        let mut m = Map::new();
        m.insert("file".into(), facts);
        m.insert("codeplug".into(), doc);
        format!("{}\n", Value::Object(m))
    } else {
        text_of(&facts, &doc)
    };
    if let Err(code) = emit(call, &text) {
        return code;
    }
    if !shared {
        let _ = writeln!(call.err, "{LOCAL_NOTICE}");
    }
    rigpack_cli::OK
}
