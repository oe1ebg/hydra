//! Helpers of the tests of layout resolution and secret data: the synthetic images of `conformance/directory/` and
//! their MANIFEST. Nothing here opens a file outside the repository, a network or a device.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub type Entry = BTreeMap<String, String>;

pub fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/directory")
}

/// The MANIFEST has one flat JSON object of text values per line.
pub fn manifest() -> Vec<Entry> {
    let text = std::fs::read_to_string(dir().join("MANIFEST.json")).unwrap();
    text.lines()
        .filter(|l| l.starts_with('{'))
        .map(|l| {
            let parts: Vec<&str> = l.split('"').collect();
            let mut e = Entry::new();
            let mut i = 1;
            while i + 2 < parts.len() {
                e.insert(parts[i].to_owned(), parts[i + 2].to_owned());
                i += 4;
            }
            e
        })
        .collect()
}

pub fn read(name: &str) -> Vec<u8> {
    std::fs::read(dir().join(name)).unwrap()
}

/// The lines of one kind of one image.
pub fn lines<'a>(m: &'a [Entry], file: &str, kind: &str) -> Vec<&'a Entry> {
    m.iter()
        .filter(|e| e["file"] == file && e["type"] == kind)
        .collect()
}

/// The names of the images that have a `layout` line.
pub fn layout_images(m: &[Entry]) -> Vec<String> {
    m.iter()
        .filter(|e| e["type"] == "layout")
        .map(|e| e["file"].clone())
        .collect()
}

/// The lower-case hex of bytes.
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Standard base64 with padding.
pub fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Every text form in which bytes could leak into a document: hex (both cases), base64 (the three alignments: the
/// bytes, and the bytes after one and two dropped bytes), text (each byte as one character) and the SHA-256 hash.
pub fn encodings(b: &[u8]) -> Vec<String> {
    let mut v = vec![
        hex(b),
        hex(b).to_uppercase(),
        b.iter().map(|&x| x as char).collect::<String>(),
        rigpack_codec::format::walker::sha256_hex(b),
    ];
    for skip in 0..3 {
        if b.len() > skip + 3 {
            // whole groups of three bytes only: the characters of a partial group depend on the bytes around it
            let end = skip + (b.len() - skip) / 3 * 3;
            v.push(base64(&b[skip..end]));
        }
    }
    v
}

/// Where a piece of a document sits and what it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    /// The marker.
    Marker,
    /// The content as hex (a zero piece is all zero bytes).
    Content(Vec<u8>),
    /// The place and the length only.
    PlaceOnly,
}

pub type Piece = (u64, u64, Shown);

fn unknown_pieces(list: &serde_json::Value, base: u64, out: &mut Vec<Piece>) {
    for e in list.as_array().unwrap() {
        let offset = base + e["offset"].as_u64().unwrap();
        let len = e["length"].as_u64().unwrap();
        let shown = if rigpack_codec::secrets::is_marker(&e["unknown_hex"]) {
            Shown::Marker
        } else if let Some(h) = e.get("unknown_hex").and_then(|v| v.as_str()) {
            Shown::Content(
                (0..h.len() / 2)
                    .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
                    .collect(),
            )
        } else if e.get("zero").is_some() {
            Shown::Content(vec![0; len as usize])
        } else {
            assert!(e.get("sha256").is_none() && e.get("b64z").is_none(), "{e}");
            Shown::PlaceOnly
        };
        out.push((offset, len, shown));
    }
}

fn from_hex(h: &str) -> Vec<u8> {
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

/// What a text member of a field or an unknown-bits entry shows: the marker, content or nothing.
fn shown_of(v: Option<&serde_json::Value>) -> Shown {
    match v {
        Some(v) if rigpack_codec::secrets::is_marker(v) => Shown::Marker,
        Some(v) => Shown::Content(from_hex(v.as_str().unwrap())),
        None => Shown::PlaceOnly,
    }
}

/// A byte that several parts of a record share (a field of some bits, the unknown bits of the byte): the marker wins,
/// then place only, and shown parts are put together with a bitwise or.
fn merge_byte(into: &mut std::collections::BTreeMap<u64, Shown>, at: u64, part: Shown) {
    use Shown::*;
    let old = into.remove(&at);
    let new = match (old, part) {
        (None, p) => p,
        (Some(Marker), _) | (_, Marker) => Marker,
        (Some(PlaceOnly), _) | (_, PlaceOnly) => PlaceOnly,
        (Some(Content(a)), Content(b)) => Content(vec![a[0] | b[0]]),
    };
    into.insert(at, new);
}

fn buffer_pieces(v: &serde_json::Value, base: u64, out: &mut Vec<Piece>) {
    let mut shared = std::collections::BTreeMap::new();
    for f in v["fields"].as_array().unwrap() {
        let offset = base + f["offset"].as_u64().unwrap();
        let len = f["length"].as_u64().unwrap();
        if f.get("absent").is_some() {
            continue;
        }
        let shown = shown_of(f.get("hex"));
        // a phone number has its length byte and its counted digits in `hex`, and the other digits in `tail_hex`
        let own = match &shown {
            Shown::Content(c) => c.len() as u64,
            _ => len,
        };
        if own < len {
            let tail = match f.get("tail_hex") {
                Some(_) => shown_of(f.get("tail_hex")),
                None => Shown::PlaceOnly,
            };
            out.push((offset + own, len - own, tail));
        }
        if f.get("mask").is_some() {
            for i in 0..own {
                let part = match &shown {
                    Shown::Content(c) => Shown::Content(vec![c[i as usize]]),
                    other => other.clone(),
                };
                merge_byte(&mut shared, offset + i, part);
            }
        } else {
            out.push((offset, own, shown));
        }
    }
    for u in v["unknown_bits"].as_array().into_iter().flatten() {
        let at = base + u["offset"].as_u64().unwrap();
        merge_byte(&mut shared, at, shown_of(u.get("unknown_hex")));
    }
    out.extend(shared.into_iter().map(|(at, s)| (at, 1, s)));
    unknown_pieces(&v["unknown"], base, out);
}

/// Every piece of a document with its place in the image: the header, the records and the bytes after the records.
pub fn flatten(doc: &serde_json::Value) -> Vec<Piece> {
    let mut out = Vec::new();
    buffer_pieces(&doc["header"], 0, &mut out);
    for m in doc["modules"].as_array().unwrap() {
        for n in m["nodes"].as_array().unwrap() {
            for r in n["records"].as_array().unwrap() {
                buffer_pieces(r, r["position"].as_u64().unwrap(), &mut out);
            }
            if let Some(rest) = n["rest"].as_object() {
                let base = n["data_position"].as_u64().unwrap();
                unknown_pieces(&rest["unknown"], base, &mut out);
            }
        }
    }
    out.sort_by_key(|p| (p.0, p.1));
    out
}

/// The whole chunks of 8 bytes of a range: each is searched for in an output.
pub fn chunks8(b: &[u8]) -> Vec<&[u8]> {
    b.chunks(8).filter(|c| c.len() == 8).collect()
}

/// The record that the fields, the unknown bits and the unknown bytes give back, and for each byte the number of
/// parts that claim a bit of it more than once (0 or 1: no bit is claimed twice).
pub fn put_back(d: &hydra_pack::layout::DecodedRecord<'_>, rec: &[u8]) -> (Vec<u8>, Vec<u32>) {
    let mut back = vec![0u8; rec.len()];
    let mut claimed = vec![0u8; rec.len()];
    let mut twice = vec![0u32; rec.len()];
    let mut claim = |at: usize, mask: u8, value: u8| {
        twice[at] += u32::from(claimed[at] & mask != 0);
        claimed[at] |= mask;
        back[at] |= value & mask;
    };
    for f in &d.fields {
        let Some(v) = f.value else { continue };
        for (i, b) in v.iter().enumerate() {
            let mask = if f.mask == 0 {
                0xFF
            } else {
                (f.mask >> (8 * i.min(3))) as u8
            };
            claim(f.offset + i, mask, *b);
        }
    }
    for s in &d.unknown {
        for (i, b) in rec.iter().enumerate().skip(s.offset).take(s.len) {
            claim(i, 0xFF, *b);
        }
    }
    for u in &d.unknown_bits {
        claim(u.offset, u.mask, rec[u.offset]);
    }
    assert!(claimed.iter().all(|&c| c == 0xFF));
    (back, twice)
}
