//! The tables of an image (capability `codeplug-tables`): the digital channels, the analog channels, the contacts
//! and the zones of a first-family image, decoded from the records of their nodes.
//!
//! A table lists the live records of its node in logical order and no other record. A field shows its decoded value,
//! its status and its place. A value that does not decode, or is not in its list, shows its stored form and a mark;
//! nothing is replaced by a default and nothing is guessed. A field that overlaps a hidden range shows the kit's
//! marker. The module works on byte buffers only, does no I/O and never panics. Its output holds record content, so
//! only the local audience gets it.

use rigpack_codec::format::walker::hex;
use rigpack_codec::secrets::marker;
use serde_json::{json, Map, Value};

use crate::image::{Directory, Node};
use crate::layout::{
    declared_fields, decode_record, field_specs, phone_used, FieldSpec, Holds, LayoutId, Rep,
    ValueType, MEMBER_ENTRIES, MEMBER_KINDS, NODE_35, NODE_36,
};

/// Which ranges of the image are hidden, and whether the output shows them.
#[derive(Debug, Clone, Copy)]
pub struct Hide<'a> {
    /// Sorted, merged (start, end) pairs in the image.
    pub ranges: &'a [(u64, u64)],
    pub reveal: bool,
}

impl Hide<'_> {
    fn hides(&self, start: u64, end: u64) -> bool {
        !self.reveal && self.ranges.iter().any(|&(a, b)| a < end && start < b)
    }
}

fn find<'d, 'a>(dir: &'d Directory<'a>, id: u16) -> Option<&'d Node<'a>> {
    dir.modules
        .iter()
        .flat_map(|m| m.nodes.iter())
        .find(|n| n.table_id == id)
}

fn record_base(n: &Node<'_>, index: usize, len: usize) -> u64 {
    n.data_position
        .saturating_add((index as u64).saturating_mul(len as u64))
}

fn u16_at(rec: &[u8], offset: usize) -> Option<u16> {
    let b = rec.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn is_control(c: char) -> bool {
    let u = c as u32;
    u < 0x20 || u == 0x7F || (0x80..=0x9F).contains(&u)
}

/// A decoded value: the value, the other members of the document, the marks and the bytes after the terminator of
/// a name.
struct Decoded {
    value: Value,
    extra: Vec<(&'static str, Value)>,
    marks: Vec<&'static str>,
    after: Option<String>,
}

impl Decoded {
    fn new(value: impl Into<Value>) -> Decoded {
        Decoded {
            value: value.into(),
            extra: Vec::new(),
            marks: Vec::new(),
            after: None,
        }
    }

    fn with(mut self, key: &'static str, v: impl Into<Value>) -> Decoded {
        self.extra.push((key, v.into()));
        self
    }

    fn mark(mut self, m: &'static str) -> Decoded {
        self.marks.push(m);
        self
    }
}

/// Decode a name: UTF-16 little endian up to the first 0x0000 unit, or 16 units when there is none.
fn decode_name(bytes: &[u8]) -> Decoded {
    let units: Vec<u16> = (0..bytes.len() / 2)
        .map(|i| u16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]))
        .collect();
    let end = units.iter().position(|&u| u == 0);
    let text_units = &units[..end.unwrap_or(units.len())];
    let after = end
        .map(|e| &bytes[((e + 1) * 2).min(bytes.len())..])
        .filter(|rest| rest.iter().any(|&b| b != 0));
    let mut marks = Vec::new();
    let mut text = String::new();
    let mut ok = true;
    for c in char::decode_utf16(text_units.iter().copied()) {
        match c {
            Ok(c) if is_control(c) => {
                marks.push("control_character");
                ok = false;
                break;
            }
            Ok(c) => text.push(c),
            Err(_) => {
                marks.push("not_decoded");
                ok = false;
                break;
            }
        }
    }
    let value = if ok {
        Value::String(text)
    } else {
        json!({ "hex": hex(bytes) })
    };
    let after_hex = after.map(hex);
    if after_hex.is_some() {
        marks.push("bytes_after_terminator");
    }
    Decoded {
        value,
        extra: Vec::new(),
        marks,
        after: after_hex,
    }
}

/// The number that a field holds: the bytes as a little-endian number, cut to the mask of the field.
pub fn raw_number(spec: &FieldSpec, bytes: &[u8]) -> u32 {
    let mut n = 0u32;
    for (i, b) in bytes.iter().take(4).enumerate() {
        n |= u32::from(*b) << (8 * i);
    }
    if spec.mask == 0 {
        n
    } else {
        (n & spec.mask) >> spec.mask.trailing_zeros()
    }
}

/// The bytes of a field with every bit outside its mask clear: what its stored form holds.
pub fn own_bytes(spec: &FieldSpec, bytes: &[u8]) -> Vec<u8> {
    if spec.mask == 0 {
        return bytes.to_vec();
    }
    bytes
        .iter()
        .enumerate()
        .map(|(i, b)| *b & (spec.mask >> (8 * i.min(3))) as u8)
        .collect()
}

/// The number in tenths with one decimal, in integer arithmetic.
fn tenths(n: u32) -> String {
    format!("{}.{}", n / 10, n % 10)
}

fn decode_plain(spec: &FieldSpec, n: u32) -> Decoded {
    let label = u16::try_from(n)
        .ok()
        .and_then(|v| spec.values.iter().find(|(x, _)| *x == v))
        .map(|(_, l)| *l);
    let mut d = Decoded::new(n);
    match label {
        Some(l) => d = d.with("label", l),
        None if spec.closed => d = d.mark("not_known"),
        None => {}
    }
    d
}

const TONE_KINDS: [&str; 4] = ["none", "CTCSS", "DCS", "DCS inverted"];

/// The digits of a DCS code that is written in octal digits: three digits, each 0 to 7.
fn dcs_digits(n: u32) -> Option<String> {
    (n <= 999 && n / 100 <= 7 && n / 10 % 10 <= 7 && n % 10 <= 7).then(|| format!("{n:03}"))
}

fn decode_number(spec: &FieldSpec, n: u32) -> Decoded {
    match spec.rep {
        Rep::Plain | Rep::Target | Rep::ContactRef => {
            let d = decode_plain(spec, n);
            match spec.rep {
                Rep::Plain => d,
                _ if n == 0 => Decoded::new(0).with("label", "none"),
                Rep::Target => Decoded::new(n).mark("target_not_decoded"),
                _ => Decoded::new(n),
            }
        }
        Rep::Range { min, max, unit } => {
            if (min..=max).contains(&n) {
                let d = Decoded::new(n);
                if unit.is_empty() {
                    d
                } else {
                    d.with("unit", unit)
                }
            } else {
                Decoded::new(n).mark("not_known")
            }
        }
        Rep::Timeout if n == 0 => Decoded::new(0).with("label", "no limit").with("stored", 0),
        Rep::Timeout => Decoded::new(u64::from(n) * 5)
            .with("unit", "s")
            .with("stored", n),
        Rep::Negative { min, max } => {
            if (min..=max).contains(&n) {
                Decoded::new(-i64::from(n))
                    .with("unit", "dBm")
                    .with("stored", n)
            } else {
                Decoded::new(n).with("stored", n).mark("not_known")
            }
        }
        Rep::Step {
            min,
            max,
            step,
            unit,
        } => {
            if (min..=max).contains(&n) && (n - min).is_multiple_of(step) {
                Decoded::new(n).with("unit", unit)
            } else {
                Decoded::new(n).mark("not_known")
            }
        }
        Rep::OneOf { set, unit } => {
            if set.contains(&n) {
                Decoded::new(n).with("unit", unit)
            } else {
                Decoded::new(n).mark("not_known")
            }
        }
        Rep::Frequency => Decoded::new(n).with("unit", "Hz"),
        Rep::AnalogTone => {
            let (kind, v) = ((n >> 14) as usize, n & 0x3FFF);
            let d = Decoded::new(v).with("label", TONE_KINDS[kind & 3]);
            match kind & 3 {
                0 => d.with("text", "none"),
                1 => d
                    .with("unit", "0.1 Hz")
                    .with("text", format!("CTCSS {} Hz", tenths(v))),
                k => match dcs_digits(v) {
                    Some(t) if k == 2 => d.with("text", format!("DCS {t}")),
                    Some(t) => d.with("text", format!("DCS inverted {t}")),
                    None => d.mark("not_known"),
                },
            }
        }
        Rep::Dcs => match n {
            0..=0o777 => Decoded::new(n).with("text", format!("{n:03o}")),
            _ => Decoded::new(n).mark("not_known"),
        },
        Rep::Ctcss => Decoded::new(n)
            .with("unit", "0.1 Hz")
            .with("text", format!("{} Hz", tenths(n))),
        Rep::Revert => match n {
            0 => Decoded::new(0).with("label", "none"),
            0xFFFF => Decoded::new(n).with("label", "this channel"),
            _ => Decoded::new(n).mark("not_resolved"),
        },
        Rep::Phone => Decoded::new(n),
    }
}

/// A phone number: the length byte, then 16 digit bytes. The digits that the length counts are the number.
fn decode_phone(bytes: &[u8]) -> Decoded {
    let len = bytes.first().copied().unwrap_or(0);
    let digits = bytes.get(1..1 + phone_used(len)).unwrap_or(&[]);
    if len <= 16 && digits.iter().all(|d| *d <= 9) {
        Decoded::new(
            digits
                .iter()
                .map(|d| char::from(b'0' + d))
                .collect::<String>(),
        )
    } else {
        Decoded::new(len).mark("not_known")
    }
}

/// Decode the bytes of a field. The slice has exactly the width of the field, or is the part of a phone number.
fn decode(spec: &FieldSpec, bytes: &[u8]) -> Decoded {
    match spec.ty {
        ValueType::Name => decode_name(bytes),
        ValueType::Phone => decode_phone(bytes),
        _ => decode_number(spec, raw_number(spec, bytes)),
    }
}

/// The bytes of a field in a record. None when the field does not fit entirely into the record.
pub fn field_bytes<'r>(spec: &FieldSpec, rec: &'r [u8]) -> Option<&'r [u8]> {
    spec.offset
        .checked_add(spec.width)
        .and_then(|end| rec.get(spec.offset..end))
}

/// The bytes of a field that its stored form holds: the field itself, but for a phone number the length byte and the
/// digits that it counts. The other digit bytes can hold digits of an older number; local output hides them.
pub fn stored_bytes<'r>(spec: &FieldSpec, bytes: &'r [u8]) -> &'r [u8] {
    match (spec.ty, bytes.first()) {
        (ValueType::Phone, Some(&l)) => &bytes[..1 + phone_used(l)],
        _ => bytes,
    }
}

fn put_decoded(m: &mut Map<String, Value>, d: Decoded) {
    m.insert("value".into(), d.value);
    for (k, v) in d.extra {
        m.insert(k.into(), v);
    }
    if let Some(a) = d.after {
        m.insert("after_terminator".into(), a.into());
    }
    if !d.marks.is_empty() {
        m.insert("marks".into(), json!(d.marks));
    }
}

/// The document of one field of a record at image position `base`.
pub fn field_json(spec: &FieldSpec, rec: &[u8], base: u64, hide: &Hide<'_>) -> Value {
    let mut m = Map::new();
    m.insert("name".into(), spec.name.into());
    m.insert("offset".into(), spec.offset.into());
    m.insert("length".into(), spec.width.into());
    if spec.mask != 0 {
        m.insert("mask".into(), spec.mask.into());
    }
    m.insert("status".into(), spec.status.name().into());
    match field_bytes(spec, rec) {
        None => {
            m.insert("absent".into(), true.into());
        }
        Some(b) => {
            let start = base.saturating_add(spec.offset as u64);
            if hide.hides(start, start.saturating_add(spec.width as u64)) {
                m.insert("value".into(), marker());
            } else {
                put_decoded(&mut m, decode(spec, b));
            }
        }
    }
    Value::Object(m)
}

/// The decoded value of the bytes of a field, with its marks. None when the bytes are not those of the field.
pub fn field_value(spec: &FieldSpec, bytes: &[u8]) -> Option<Value> {
    if bytes.len() != spec.width {
        return None;
    }
    let mut m = Map::new();
    put_decoded(&mut m, decode(spec, bytes));
    Some(Value::Object(m))
}

/// The physical slot of node 704 that a transmit contact names, as the reference of a field.
fn contact_target(dir: &Directory<'_>, slot: u16, hide: &Hide<'_>) -> Option<Value> {
    let n = find(dir, 704)?;
    let phys = usize::from(slot).checked_sub(1)?;
    let live = n.live.iter().find(|l| l.physical == phys)?;
    let rec = n.records.get(phys)?;
    let spec = field_specs(Some(LayoutId::FirstFamily), 704).first()?;
    let base = record_base(n, phys, rec.bytes.len());
    Some(json!({
        "table": "contacts",
        "position": live.logical,
        "index": phys,
        "name": field_json(spec, rec.bytes, base, hide),
    }))
}

fn entry_field(
    dir: &Directory<'_>,
    spec: &FieldSpec,
    rec: &[u8],
    base: u64,
    hide: &Hide<'_>,
) -> Value {
    let mut v = field_json(spec, rec, base, hide);
    if spec.rep == Rep::ContactRef {
        let shown = v.get("value").is_some_and(|x| x.get("redacted").is_none());
        if let (true, Some(b)) = (shown, field_bytes(spec, rec)) {
            let slot = raw_number(spec, b);
            if slot != 0 {
                let t = u16::try_from(slot)
                    .ok()
                    .and_then(|s| contact_target(dir, s, hide));
                if let Value::Object(o) = &mut v {
                    match t {
                        Some(t) => o.insert("target".into(), t),
                        None => o.insert("not_resolved".into(), true.into()),
                    };
                }
            }
        }
    }
    v
}

fn simple_table(
    dir: &Directory<'_>,
    node: u16,
    specs: &[FieldSpec],
    hide: &Hide<'_>,
) -> Vec<Value> {
    let Some(n) = find(dir, node) else {
        return Vec::new();
    };
    n.live
        .iter()
        .filter_map(|l| {
            let rec = n.records.get(l.physical)?;
            let base = record_base(n, l.physical, rec.bytes.len());
            Some(json!({
                "position": l.logical,
                "index": l.physical,
                "fields": specs.iter().map(|s| entry_field(dir, s, rec.bytes, base, hide)).collect::<Vec<_>>(),
            }))
        })
        .collect()
}

/// How many members of a zone fit into a member list record of `len` bytes: member i is at entry 2i-1, so a count
/// c fits when `start + width x (2c - 1)` is at most the record length.
pub fn member_fit(len: usize) -> usize {
    let e = MEMBER_ENTRIES;
    let room = len.saturating_sub(e.start) / e.width;
    // entries needed for c members: 2c - 1
    room.div_ceil(2)
}

/// The members of a zone that are shown: the count of node 36, cut at the entries that fit.
fn member_plan(count: usize, list_len: usize) -> (usize, bool) {
    let fit = member_fit(list_len);
    (count.min(fit), count > fit)
}

fn entry_spec(
    name: &'static str,
    abs: usize,
    values: &'static [(u16, &'static str)],
    closed: bool,
) -> FieldSpec {
    FieldSpec {
        node: MEMBER_ENTRIES.node,
        name,
        offset: abs,
        width: 2,
        mask: 0,
        ty: ValueType::U16,
        rep: Rep::Plain,
        values,
        closed,
        status: MEMBER_ENTRIES.status,
        files: true,
    }
}

fn target_json(dir: &Directory<'_>, kind: u16, position: u16, hide: &Hide<'_>) -> Option<Value> {
    let r = MEMBER_ENTRIES.position;
    if position < r.first || r.none.contains(&position) {
        return None;
    }
    let (_, node, table) = *r.targets.iter().find(|(k, _, _)| *k == kind)?;
    let n = find(dir, node)?;
    let phys = match r.holds {
        Holds::LogicalPosition => n.resolve_logical(position as usize)?,
        Holds::PhysicalSlot => (position as usize).checked_sub(r.first as usize)?,
    };
    let rec = n.records.get(phys)?;
    let spec = field_specs(Some(LayoutId::FirstFamily), node).first()?;
    let base = record_base(n, phys, rec.bytes.len());
    Some(json!({
        "table": table,
        "position": position,
        "index": phys,
        "name": field_json(spec, rec.bytes, base, hide),
    }))
}

fn zone_json(
    dir: &Directory<'_>,
    n36: &Node<'_>,
    n35: Option<&Node<'_>>,
    logical: usize,
    physical: usize,
    hide: &Hide<'_>,
) -> Option<Value> {
    let rec = n36.records.get(physical)?;
    let base = record_base(n36, physical, rec.bytes.len());
    let fields: Vec<Value> = NODE_36
        .iter()
        .map(|s| field_json(s, rec.bytes, base, hide))
        .collect();
    let mut marks: Vec<&str> = Vec::new();
    let count_spec = &NODE_36[1];
    let count_hidden = {
        let start = base.saturating_add(count_spec.offset as u64);
        hide.hides(start, start.saturating_add(count_spec.width as u64))
    };
    let count = u16_at(rec.bytes, count_spec.offset).map(usize::from);
    let list = n35.and_then(|n| n.records.get(physical).map(|r| (n, r)));
    let mut members = Vec::new();
    let member_list = match list {
        None => {
            marks.push("member_list_absent");
            json!({"link": "unconfirmed", "absent": true})
        }
        Some((n, lr)) => {
            let lbase = record_base(n, physical, lr.bytes.len());
            let lfields: Vec<Value> = NODE_35
                .iter()
                .map(|s| field_json(s, lr.bytes, lbase, hide))
                .collect();
            if count_hidden {
                marks.push("members_hidden");
            } else if let Some(c) = count {
                let (shown, exceeds) = member_plan(c, lr.bytes.len());
                if exceeds {
                    marks.push("count_exceeds_record");
                }
                let own = u16_at(lr.bytes, NODE_35[1].offset).map(usize::from);
                if own.is_some_and(|o| o != c) {
                    marks.push("member_count_differs");
                }
                for i in 1..=shown {
                    members.push(member_json(dir, lr.bytes, lbase, i, hide));
                }
            }
            json!({"link": "unconfirmed", "index": physical, "fields": lfields})
        }
    };
    Some(json!({
        "position": logical,
        "index": physical,
        "fields": fields,
        "member_list": member_list,
        "members": members,
        "marks": marks,
    }))
}

fn member_json(dir: &Directory<'_>, list: &[u8], lbase: u64, i: usize, hide: &Hide<'_>) -> Value {
    let e = MEMBER_ENTRIES;
    let off = e.start + e.width * (2 * i - 2);
    let copy = e.start + e.width * (2 * i - 1);
    let pos_spec = entry_spec(e.position.name, off + e.position.offset, &[], false);
    let kind_spec = entry_spec("kind", off + e.kind_offset, MEMBER_KINDS, true);
    let mut pos = field_json(&pos_spec, list, lbase, hide);
    let kind = field_json(&kind_spec, list, lbase, hide);
    let mut marks: Vec<&str> = Vec::new();
    let shown = |v: &Value| v.get("value").is_some_and(|x| x.get("redacted").is_none());
    if shown(&pos) && shown(&kind) {
        let p = u16_at(list, pos_spec.offset);
        let k = u16_at(list, kind_spec.offset);
        let target = p.zip(k).and_then(|(p, k)| target_json(dir, k, p, hide));
        if let Value::Object(o) = &mut pos {
            match target {
                Some(t) => {
                    o.insert("target".into(), t);
                }
                None => {
                    o.insert("not_resolved".into(), true.into());
                }
            }
        }
    }
    if let (Some(a), Some(b)) = (list.get(off..off + e.width), list.get(copy..copy + e.width)) {
        if a != b {
            marks.push("copy_differs");
        }
    }
    json!({"number": i, "entry_offset": off, "position": pos, "kind": kind, "marks": marks})
}

/// Whether the pack decodes tables for a layout.
pub fn has_tables(layout: LayoutId) -> bool {
    layout == LayoutId::FirstFamily
}

/// The tables of a first-family image. None for every other layout.
pub fn build(dir: &Directory<'_>, layout: Option<LayoutId>, hide: &Hide<'_>) -> Option<Value> {
    if !layout.is_some_and(has_tables) {
        return None;
    }
    let spec = |node| field_specs(layout, node);
    let zones: Vec<Value> = match find(dir, 36) {
        None => Vec::new(),
        Some(n36) => {
            let n35 = find(dir, 35);
            n36.live
                .iter()
                .filter_map(|l| zone_json(dir, n36, n35, l.logical, l.physical, hide))
                .collect()
        }
    };
    Some(json!({
        "digital_channels": simple_table(dir, 38, spec(38), hide),
        "analog_channels": simple_table(dir, 39, spec(39), hide),
        "contacts": simple_table(dir, 704, spec(704), hide),
        "zones": zones,
    }))
}

/// The bytes of the five nodes that no declared field and no shown member entry explains, as (start, end) pairs in
/// the image, also those outside a whole record. They have no known meaning, and the pack cannot rule out a password,
/// a key or an identifier in them, so local output hides them (capability `codeplug-tables`). Other layouts give none.
pub fn undecoded_ranges(dir: &Directory<'_>, layout: Option<LayoutId>) -> Vec<(u64, u64)> {
    undecoded(dir, layout, true)
}

/// Like [`undecoded_ranges`], but also with the member entries that the tables show. The raw records hide these
/// bytes too: the tables view decodes them, the raw view has no meaning for them.
pub fn undecoded_ranges_all(dir: &Directory<'_>, layout: Option<LayoutId>) -> Vec<(u64, u64)> {
    undecoded(dir, layout, false)
}

fn undecoded(dir: &Directory<'_>, layout: Option<LayoutId>, keep_shown: bool) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    if layout != Some(LayoutId::FirstFamily) {
        return out;
    }
    for m in &dir.modules {
        for n in &m.nodes {
            // damage can hit one of the two ids of a node, so either one counts
            if ![n.table_id, n.header_id]
                .iter()
                .any(|id| matches!(id, 38 | 39 | 704 | 36 | 35))
            {
                continue;
            }
            let fields = declared_fields(layout, n.table_id);
            for r in &n.records {
                let base = record_base(n, r.index, r.bytes.len());
                let keep = if n.table_id == 35 && keep_shown {
                    let shown = shown_entries(dir, r.index, r.bytes.len());
                    let e = MEMBER_ENTRIES;
                    Some((e.start, e.start + e.width * shown))
                } else {
                    None
                };
                for s in decode_record(fields, r.bytes).unknown {
                    let (a, b) = (s.offset, s.offset + s.len);
                    let mut parts = Vec::new();
                    match keep {
                        Some((ka, kb)) => {
                            if a < ka.min(b) {
                                parts.push((a, ka.min(b)));
                            }
                            if kb.max(a) < b {
                                parts.push((kb.max(a), b));
                            }
                        }
                        None => parts.push((a, b)),
                    }
                    for (x, y) in parts {
                        out.push((base.saturating_add(x as u64), base.saturating_add(y as u64)));
                    }
                }
            }
            // the bytes that no given record holds: a node without a record length, or a cut record
            let held = n.records.iter().map(|r| r.bytes.len()).sum::<usize>();
            if held < n.data.len() {
                let at = |offset: usize| n.data_position.saturating_add(offset as u64);
                out.push((at(held), at(n.data.len())));
            }
        }
    }
    out
}

/// The member entries of the list at a physical index that the zone of the same index shows.
fn shown_entries(dir: &Directory<'_>, physical: usize, list_len: usize) -> usize {
    let Some(n36) = find(dir, 36) else { return 0 };
    if !n36.live.iter().any(|l| l.physical == physical) {
        return 0;
    }
    let Some(rec) = n36.records.get(physical) else {
        return 0;
    };
    let Some(count) = u16_at(rec.bytes, NODE_36[1].offset) else {
        return 0;
    };
    let (m, _) = member_plan(usize::from(count), list_len);
    if m == 0 {
        0
    } else {
        2 * m - 1
    }
}
