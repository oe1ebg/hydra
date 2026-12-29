//! The output of an image (capability `secret-data`): a document in the kit's form, where every hidden range is the
//! kit's redaction marker `{"redacted": true}` and the unknown bytes are the kit's `unknown_hex` entries.
//!
//! Two audiences. `Local` is the output for the person who owns the image: it shows the unknown bytes, and it shows
//! the hidden ranges only with the option `reveal_hidden`. `Shared` is the output for another person: it never shows
//! a hidden range, and it shows no content of a region with no declared meaning, only its place and length. The
//! image buffer is never changed.

use rigpack_codec::format::walker::{hex, segment, unknown_entry};
use rigpack_codec::secrets::marker;
use serde_json::{json, Map, Value};

use super::{hidden_ranges, is_mismatch, Hidden, Place};
use crate::image::{
    read_directory, record_limit, DirectoryError, RecordClass, HEADER_LEN, NODE_HEADER_LEN,
};
use crate::layout::{self, decode_record, DecodedRecord, FieldDecl, FieldSpec};
use crate::tables;

/// For whom the output is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    /// The owner of the image, on their own machine.
    Local,
    /// Another person.
    Shared,
}

impl Audience {
    pub fn name(self) -> &'static str {
        match self {
            Audience::Local => "local",
            Audience::Shared => "shared",
        }
    }
}

/// The options of the output.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// Show the hidden ranges in local output. Off by default. Shared output ignores it.
    pub reveal_hidden: bool,
    /// Show each unknown-bytes entry outside the hidden ranges by place and length only, also in local output: no
    /// content and no zero flag. Off by default. Hidden ranges keep the marker.
    pub hide_unknown_content: bool,
}

/// The fields of the image header that the pack knows apart from the hidden range: the start of the directory header
/// (module count, format flag and the ASCII magic), the model code, the model string, the firmware version and the
/// position of the module table. Every other header byte is an unknown byte.
const HEADER_FIELDS: &[FieldDecl] = &[
    FieldDecl {
        name: "directory_start",
        offset: 0,
        len: 6,
        mask: 0,
    },
    FieldDecl {
        name: "model_code",
        offset: 0x0B,
        len: 16,
        mask: 0,
    },
    FieldDecl {
        name: "model_string",
        offset: 0x3C,
        len: 28,
        mask: 0,
    },
    FieldDecl {
        name: "firmware_version",
        offset: 0x6C,
        len: 12,
        mask: 0,
    },
    FieldDecl {
        name: "module_table_position",
        offset: 0xC4,
        len: 4,
        mask: 0,
    },
];

/// The header fields whose bytes are text: with `hide_unknown_content` on they show their text up to the first zero
/// byte and the count of the bytes after it, never the bytes.
const HEADER_TEXT_FIELDS: &[&str] = &["model_code", "model_string", "firmware_version"];

/// The text of a header value up to its first zero byte, and the count of the bytes after that zero byte. The text is
/// none when that part is not ASCII. A value with no zero byte has no rest.
pub fn header_text(raw: &[u8]) -> (Option<String>, usize) {
    let end = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
    let text = raw[..end]
        .is_ascii()
        .then(|| String::from_utf8_lossy(&raw[..end]).into_owned());
    let rest = if end < raw.len() {
        raw.len() - end - 1
    } else {
        0
    };
    (text, rest)
}

/// A zero run of at least this length is a zero piece of the unknown bytes.
const MIN_ZERO: usize = 8;

struct Cx {
    audience: Audience,
    show_hidden: bool,
    /// Unknown bytes show place and length only, also for the local audience.
    place_only: bool,
    /// The hidden ranges as sorted, merged (start, end) pairs in the image.
    ranges: Vec<(u64, u64)>,
}

impl Cx {
    fn overlaps(&self, start: u64, end: u64) -> bool {
        self.ranges.iter().any(|&(a, b)| a < end && start < b)
    }

    /// The unknown bytes `buf[from..to]` of a buffer that starts at image position `base`, split at the hidden ranges.
    fn pieces(&self, name: &str, buf: &[u8], base: u64, from: usize, to: usize) -> Vec<Value> {
        let to = to.min(buf.len());
        let mut out = Vec::new();
        let mut cursor = from;
        let (lo, hi) = (
            base.saturating_add(from as u64),
            base.saturating_add(to as u64),
        );
        for &(a, b) in &self.ranges {
            if b <= lo || a >= hi {
                continue;
            }
            let a = (a.max(lo) - base) as usize;
            let b = (b.min(hi) - base) as usize;
            if cursor < a {
                self.visible(name, buf, cursor, a, &mut out);
            }
            self.hidden(name, buf, a, b, &mut out);
            cursor = b;
        }
        if cursor < to {
            self.visible(name, buf, cursor, to, &mut out);
        }
        out
    }

    fn visible(&self, name: &str, buf: &[u8], a: usize, b: usize, out: &mut Vec<Value>) {
        match self.audience {
            Audience::Local if !self.place_only => {
                for (o, l, zero) in segment(buf, a, b, MIN_ZERO) {
                    out.push(unknown_entry(name, o, &buf[o..o + l], zero));
                }
            }
            // a region with no declared meaning: its place and length only
            Audience::Local | Audience::Shared => {
                out.push(json!({"name": name, "offset": a, "length": b - a}));
            }
        }
    }

    fn hidden(&self, name: &str, buf: &[u8], a: usize, b: usize, out: &mut Vec<Value>) {
        if self.show_hidden {
            self.visible(name, buf, a, b, out);
        } else {
            out.push(json!({"name": name, "offset": a, "length": b - a, "unknown_hex": marker()}));
        }
    }

    /// The unknown bits of one byte: hidden with the marker like unknown bytes, shown with `reveal_hidden`, and only
    /// their place and mask for another person.
    fn bits(&self, name: &str, buf: &[u8], u: &layout::UnknownBits) -> Value {
        let mut m = Map::new();
        m.insert("name".into(), name.into());
        m.insert("offset".into(), u.offset.into());
        m.insert("mask".into(), u.mask.into());
        if self.audience == Audience::Local {
            if !self.show_hidden {
                m.insert("unknown_hex".into(), marker());
            } else if !self.place_only {
                let b = buf.get(u.offset).copied().unwrap_or(0) & u.mask;
                m.insert("unknown_hex".into(), hex(&[b]).into());
            }
        }
        Value::Object(m)
    }

    fn field(&self, f: &layout::DecodedField<'_>, spec: Option<&FieldSpec>, base: u64) -> Value {
        let mut m = Map::new();
        m.insert("name".into(), f.name.into());
        m.insert("offset".into(), f.offset.into());
        m.insert("length".into(), f.len.into());
        if f.mask != 0 {
            m.insert("mask".into(), f.mask.into());
        }
        match f.value {
            None => {
                m.insert("absent".into(), true.into());
            }
            // a declared field of a record shows no content to another person: its place and length only
            Some(_) if spec.is_some() && self.audience == Audience::Shared => {}
            Some(v) => {
                let start = base.saturating_add(f.offset as u64);
                let secret = self.overlaps(start, start.saturating_add(v.len() as u64));
                let hidden = secret && !self.show_hidden;
                if self.place_only && spec.is_none() && HEADER_TEXT_FIELDS.contains(&f.name) {
                    if hidden {
                        m.insert("hex".into(), marker());
                    } else {
                        let (text, rest) = header_text(v);
                        m.insert("text".into(), text.map_or(Value::Null, Value::from));
                        m.insert("rest_length".into(), rest.into());
                    }
                    return Value::Object(m);
                }
                // the stored form holds the own bits of the field only
                let stored = spec.map_or(v, |s| tables::stored_bytes(s, v));
                let own = spec.map_or_else(|| stored.to_vec(), |s| tables::own_bytes(s, stored));
                let shown = if hidden { marker() } else { hex(&own).into() };
                m.insert("hex".into(), shown);
                // the digit bytes behind the length of a phone number can hold an older number: hidden like unknown bytes
                if stored.len() < v.len() && self.audience == Audience::Local {
                    if !self.show_hidden {
                        m.insert("tail_hex".into(), marker());
                    } else if !self.place_only {
                        m.insert("tail_hex".into(), hex(&v[stored.len()..]).into());
                    }
                }
                if let Some(s) = spec {
                    m.insert("status".into(), s.status.name().into());
                    if hidden {
                        m.insert("value".into(), marker());
                    } else if let Some(Value::Object(d)) = tables::field_value(s, v) {
                        m.extend(d);
                    }
                }
            }
        }
        Value::Object(m)
    }

    fn record(
        &self,
        name: &str,
        fields: &[FieldDecl],
        specs: &[FieldSpec],
        buf: &[u8],
        base: u64,
    ) -> Value {
        let d: DecodedRecord<'_> = decode_record(fields, buf);
        let mut unknown = Vec::new();
        for s in &d.unknown {
            unknown.extend(self.pieces(name, buf, base, s.offset, s.offset + s.len));
        }
        let mut doc = json!({
            "fields": d.fields
                .iter()
                .map(|f| self.field(f, specs.iter().find(|s| s.name == f.name), base))
                .collect::<Vec<_>>(),
            "unknown": unknown,
        });
        if !d.unknown_bits.is_empty() {
            doc["unknown_bits"] = d
                .unknown_bits
                .iter()
                .map(|u| self.bits(name, buf, u))
                .collect();
        }
        doc
    }
}

/// The document of one buffer (a record, or the header) that starts at image position `base`: its declared fields
/// and its unknown bytes, with the hidden ranges applied for the audience. A field or an unknown-bytes entry that
/// overlaps a hidden range shows the marker for the overlapping bytes and keeps its place and length.
pub fn render_buffer(
    name: &str,
    fields: &[FieldDecl],
    buf: &[u8],
    base: u64,
    hidden: &[Hidden],
    audience: Audience,
    options: &Options,
) -> Value {
    let cx = Cx {
        audience,
        show_hidden: audience == Audience::Local && options.reveal_hidden,
        place_only: options.hide_unknown_content,
        ranges: merge(hidden),
    };
    cx.record(name, fields, &[], buf, base)
}

fn merge(ranges: &[Hidden]) -> Vec<(u64, u64)> {
    merge_pairs(
        ranges
            .iter()
            .map(|h| (h.position, h.position.saturating_add(h.length)))
            .collect(),
    )
}

fn merge_pairs(mut v: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    v.sort();
    let mut out: Vec<(u64, u64)> = Vec::new();
    for (a, b) in v {
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

fn class_name(c: RecordClass) -> &'static str {
    match c {
        RecordClass::Live => "live",
        RecordClass::Stale => "stale",
        RecordClass::Empty => "empty",
        RecordClass::Unlisted => "unlisted",
    }
}

/// The document of an image for an audience. An image that is not an image gives the refusal of the directory reader.
pub fn render(
    bytes: &[u8],
    audience: Audience,
    options: &Options,
) -> Result<Value, DirectoryError> {
    let dir = read_directory(bytes)?;
    let resolution = layout::resolve(&dir);
    let hidden = hidden_ranges(&dir, resolution.layout);
    let show_hidden = audience == Audience::Local && options.reveal_hidden;
    // the bytes with no known meaning in the five nodes of the tables are hidden in local output too (the owner's
    // decision of 2026-12-27); another person gets no content of them anyway
    let mut all: Vec<(u64, u64)> = merge(&hidden);
    let mut for_tables = all.clone();
    if audience == Audience::Local {
        all.extend(tables::undecoded_ranges_all(&dir, resolution.layout));
        for_tables.extend(tables::undecoded_ranges(&dir, resolution.layout));
    }
    let for_tables = merge_pairs(for_tables);
    let cx = Cx {
        audience,
        show_hidden,
        place_only: options.hide_unknown_content,
        ranges: merge_pairs(all),
    };

    let mut findings: Vec<Value> = dir
        .findings
        .iter()
        .map(|f| json!({"kind": f.kind.name(), "module": f.module, "node": f.node}))
        .collect();
    for f in &resolution.findings {
        let mut m = Map::new();
        m.insert("kind".into(), f.kind.name().into());
        if let Some(l) = f.layout {
            m.insert("layout".into(), l.name().into());
            m.insert("family".into(), l.family().into());
            m.insert("status".into(), layout::declaration(l).status.name().into());
        }
        findings.push(Value::Object(m));
    }

    let header_bytes = bytes.get(..HEADER_LEN).unwrap_or(bytes);
    let header = cx.record("header", HEADER_FIELDS, &[], header_bytes, 0);

    // nodes can share the same bytes, so the bytes outside the records have the limit that the reader has for records
    let mut left = record_limit(bytes.len());
    let mut modules = Vec::new();
    for m in &dir.modules {
        let mut nodes = Vec::new();
        for n in &m.nodes {
            let name = format!("node-{}", n.table_id);
            let mut find = |kind: &str| {
                findings.push(json!({"kind": kind, "module": m.id, "node": n.table_id}))
            };
            if is_mismatch(n) {
                find("node_id_mismatch");
            }
            let fields = layout::declared_fields(resolution.layout, n.table_id);
            let specs = layout::field_specs(resolution.layout, n.table_id);
            let mut records = Vec::new();
            for r in &n.records {
                let base = n
                    .data_position
                    .saturating_add((r.index as u64).saturating_mul(r.bytes.len() as u64));
                let mut v = cx.record(&name, fields, specs, r.bytes, base);
                if let Value::Object(o) = &mut v {
                    o.insert("index".into(), r.index.into());
                    // the class tells if the content is blank, so shared output leaves it out
                    if audience == Audience::Local {
                        o.insert("class".into(), class_name(r.class).into());
                    }
                    o.insert("position".into(), base.into());
                    o.insert("length".into(), r.bytes.len().into());
                }
                records.push(v);
            }
            // the bytes that no given record holds: a node without a record length, or a cut record
            let covered = n.records.iter().map(|r| r.bytes.len()).sum::<usize>();
            let rest = (covered < n.data.len()).then(|| {
                let length = n.data.len() - covered;
                match left.checked_sub(NODE_HEADER_LEN + length as u64) {
                    Some(l) => {
                        left = l;
                        cx.pieces(&name, n.data, n.data_position, covered, n.data.len())
                    }
                    None => {
                        find("output_limit");
                        vec![json!({"name": name, "offset": covered, "length": length})]
                    }
                }
            });
            nodes.push(json!({
                "node": n.table_id,
                "position": n.position,
                "data_position": n.data_position,
                "data_length": n.data_len,
                "record_count": n.record_count,
                "record_length": n.record_len,
                "records": records,
                "rest": rest.map(|r| json!({"offset": covered, "unknown": r})),
            }));
        }
        modules.push(json!({"module": m.id, "nodes": nodes}));
    }

    let hidden_list: Vec<Value> = hidden
        .iter()
        .map(|h| {
            let mut o = Map::new();
            o.insert("class".into(), h.class.name().into());
            o.insert("status".into(), h.status.name().into());
            match h.place {
                Place::Header => {
                    o.insert("place".into(), "header".into());
                }
                Place::Node { module, node } => {
                    o.insert("place".into(), "node".into());
                    o.insert("module".into(), module.into());
                    o.insert("node".into(), node.into());
                }
            }
            o.insert("position".into(), h.position.into());
            o.insert("length".into(), h.length.into());
            Value::Object(o)
        })
        .collect();

    let mut doc = Map::new();
    doc.insert("audience".into(), audience.name().into());
    doc.insert("layout".into(), resolution.name().into());
    if show_hidden {
        doc.insert("hidden_values_included".into(), true.into());
    }
    doc.insert("findings".into(), findings.into());
    doc.insert("hidden_ranges".into(), hidden_list.into());
    doc.insert("header".into(), header);
    doc.insert("modules".into(), modules.into());
    // the tables hold record content, so only local output has them; an image of another layout has none
    if audience == Audience::Local {
        let hide = tables::Hide {
            ranges: &for_tables,
            reveal: show_hidden,
        };
        if let Some(t) = tables::build(&dir, resolution.layout, &hide) {
            doc.insert("tables".into(), t);
        }
    }
    Ok(Value::Object(doc))
}
