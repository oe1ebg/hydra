//! The layout of an image (capability `layout-resolution`): which generation of the record layout an image has.
//! The pack decides it from the node ids and the record lengths of five deciding nodes, and from nothing else: not
//! from the model code, the model string, the image size or a record count.
//!
//! The declarations of the four layouts are in `spec/fields.json` (the kit's layout declarations: the names; the
//! record lengths in the `params` of the format). The table below is the code side of the same facts, and a test
//! compares both. The module works on byte buffers only and never panics.

use std::collections::BTreeSet;
use std::fmt;

use crate::image::Directory;

/// The generic source kind of every fact of a layout.
pub const SOURCE: &str = "analysis of vendor files";

/// The key of the format in `spec/fields.json` that holds the layouts.
pub const FORMAT_KEY: &str = "hytera_image";

/// Does a real radio confirm the fact?
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Confirmed,
    Unconfirmed,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Confirmed => "confirmed",
            Status::Unconfirmed => "unconfirmed",
        }
    }
}

/// A layout of an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayoutId {
    FirstFamily,
    OlderFamily,
    OlderVariantA,
    OlderVariantB,
}

impl LayoutId {
    /// The name of the layout in `spec/fields.json`.
    pub fn name(self) -> &'static str {
        match self {
            LayoutId::FirstFamily => "first_family",
            LayoutId::OlderFamily => "older_family",
            LayoutId::OlderVariantA => "older_variant_a",
            LayoutId::OlderVariantB => "older_variant_b",
        }
    }

    /// The layout of a name in `spec/fields.json`, or none.
    pub fn from_name(name: &str) -> Option<LayoutId> {
        [
            LayoutId::FirstFamily,
            LayoutId::OlderFamily,
            LayoutId::OlderVariantA,
            LayoutId::OlderVariantB,
        ]
        .into_iter()
        .find(|l| l.name() == name)
    }

    /// The family of the layout.
    pub fn family(self) -> &'static str {
        match self {
            LayoutId::FirstFamily => "first family",
            _ => "older family",
        }
    }

    /// The variant letter of an older-family variant.
    pub fn variant(self) -> Option<char> {
        match self {
            LayoutId::OlderVariantA => Some('A'),
            LayoutId::OlderVariantB => Some('B'),
            _ => None,
        }
    }
}

/// The contacts node of the first family.
pub const CONTACTS_FIRST: u16 = 704;
/// The contacts node of the older family.
pub const CONTACTS_OLDER: u16 = 42;

/// The declaration of one layout: the record length of each deciding node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Declaration {
    pub id: LayoutId,
    pub status: Status,
    /// Node 38 (digital channels).
    pub node_38: u32,
    /// Node 39 (analog channels).
    pub node_39: u32,
    /// The contacts node: 704 for the first family, 42 for the older family.
    pub contacts_node: u16,
    pub contacts_len: u32,
    /// Node 36 (zone names).
    pub node_36: u32,
    /// Node 35 (zone member lists); it has the sub-node flag (confirmed).
    pub node_35: u32,
}

impl Declaration {
    /// The deciding nodes with their declared record lengths.
    pub fn deciding(&self) -> [(u16, u32); 5] {
        [
            (38, self.node_38),
            (39, self.node_39),
            (self.contacts_node, self.contacts_len),
            (36, self.node_36),
            (35, self.node_35),
        ]
    }
}

/// The four declared layouts. Source kind: [`SOURCE`]. The first family and the older family are confirmed, the two
/// variants are not.
pub const DECLARATIONS: [Declaration; 4] = [
    Declaration {
        id: LayoutId::FirstFamily,
        status: Status::Confirmed,
        node_38: 120,
        node_39: 100,
        contacts_node: CONTACTS_FIRST,
        contacts_len: 160,
        node_36: 40,
        node_35: 3598,
    },
    Declaration {
        id: LayoutId::OlderFamily,
        status: Status::Confirmed,
        node_38: 96,
        node_39: 100,
        contacts_node: CONTACTS_OLDER,
        contacts_len: 48,
        node_36: 40,
        node_35: 3598,
    },
    Declaration {
        id: LayoutId::OlderVariantA,
        status: Status::Unconfirmed,
        node_38: 80,
        node_39: 76,
        contacts_node: CONTACTS_OLDER,
        contacts_len: 48,
        node_36: 40,
        node_35: 3598,
    },
    Declaration {
        id: LayoutId::OlderVariantB,
        status: Status::Unconfirmed,
        node_38: 84,
        node_39: 76,
        contacts_node: CONTACTS_OLDER,
        contacts_len: 48,
        node_36: 40,
        node_35: 3598,
    },
];

/// The declaration of a layout.
pub fn declaration(id: LayoutId) -> &'static Declaration {
    DECLARATIONS
        .iter()
        .find(|d| d.id == id)
        .unwrap_or(&DECLARATIONS[0])
}

/// The kind of a finding of the layout decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayoutFindingKind {
    LayoutNotKnown,
    LayoutVariant,
}

impl LayoutFindingKind {
    /// A stable name of the kind.
    pub fn name(self) -> &'static str {
        match self {
            LayoutFindingKind::LayoutNotKnown => "layout_not_known",
            LayoutFindingKind::LayoutVariant => "layout_variant",
        }
    }
}

/// A finding of the layout decision. It holds the kind and the layout name, never record bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutFinding {
    pub kind: LayoutFindingKind,
    /// The variant for `layout_variant`; none for `layout_not_known`.
    pub layout: Option<LayoutId>,
}

impl fmt::Display for LayoutFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind.name())?;
        if let Some(l) = self.layout {
            write!(
                f,
                ": {} of the {}, {}",
                l.name(),
                l.family(),
                declaration(l).status.name()
            )?;
        }
        Ok(())
    }
}

/// The result of the layout decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// The layout, or none for "not known".
    pub layout: Option<LayoutId>,
    pub findings: Vec<LayoutFinding>,
}

impl Resolution {
    /// The name of the layout, or `not_known`.
    pub fn name(&self) -> &'static str {
        self.layout.map_or("not_known", LayoutId::name)
    }
}

/// The distinct record lengths that nodes with the table id `node` have. A node without a defined record length does
/// not count.
fn lengths_of(dir: &Directory<'_>, node: u16) -> BTreeSet<u32> {
    dir.modules
        .iter()
        .flat_map(|m| m.nodes.iter())
        .filter(|n| n.table_id == node)
        .filter_map(|n| n.record_len)
        .collect()
}

fn matches(dir: &Directory<'_>, d: &Declaration) -> bool {
    let other = if d.contacts_node == CONTACTS_FIRST {
        CONTACTS_OLDER
    } else {
        CONTACTS_FIRST
    };
    // the contacts node of the other family counts by its id alone, also without records
    if dir
        .modules
        .iter()
        .flat_map(|m| &m.nodes)
        .any(|n| n.table_id == other)
    {
        return false;
    }
    d.deciding()
        .iter()
        .all(|&(node, len)| lengths_of(dir, node) == BTreeSet::from([len]))
}

/// Name the layout of an image from its directory. A layout that is not known gives the finding `layout_not_known`,
/// a variant gives `layout_variant`; neither refuses the image.
pub fn resolve(dir: &Directory<'_>) -> Resolution {
    let layout = DECLARATIONS.iter().find(|d| matches(dir, d)).map(|d| d.id);
    let findings = match layout {
        None => vec![LayoutFinding {
            kind: LayoutFindingKind::LayoutNotKnown,
            layout: None,
        }],
        Some(l) if l.variant().is_some() => vec![LayoutFinding {
            kind: LayoutFindingKind::LayoutVariant,
            layout: Some(l),
        }],
        Some(_) => Vec::new(),
    };
    Resolution { layout, findings }
}

/// A field that a layout declares: a name and a place in the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldDecl {
    pub name: &'static str,
    pub offset: usize,
    pub len: usize,
}

/// How the bytes of a field are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    /// 16 characters, UTF-16 little endian, 32 bytes.
    Name,
    /// An unsigned 16-bit integer, little endian.
    U16,
}

impl ValueType {
    /// The storage type in the kit's dictionary.
    pub fn kit_type(self) -> &'static str {
        match self {
            ValueType::Name => "utf16le",
            ValueType::U16 => "u16le",
        }
    }
}

/// A field of a record of the first family, with everything the dictionary says about it. The code side of
/// `records` and `fields` in `spec/fields.json`; a test compares both. Source kind: [`SOURCE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldSpec {
    /// The node of the record.
    pub node: u16,
    /// The short name of the field in a record.
    pub name: &'static str,
    pub offset: usize,
    /// The width in bytes.
    pub width: usize,
    pub ty: ValueType,
    /// Named values of an integer field.
    pub values: &'static [(u16, &'static str)],
    /// With `closed`, a value outside `values` is not known. Without it, `values` only names some values.
    pub closed: bool,
    pub status: Status,
}

/// The key of the record of a node in the dictionary.
pub fn record_key(node: u16) -> String {
    format!("first_family.node_{node}")
}

impl FieldSpec {
    /// The key of the field in the dictionary.
    pub fn key(&self) -> String {
        format!("{}.{}", record_key(self.node), self.name)
    }
}

const NONE: &[(u16, &str)] = &[(0, "none")];
const KINDS: &[(u16, &str)] = &[(0, "digital"), (1, "analog")];

const fn spec(
    node: u16,
    name: &'static str,
    offset: usize,
    ty: ValueType,
    status: Status,
) -> FieldSpec {
    FieldSpec {
        node,
        name,
        offset,
        width: match ty {
            ValueType::Name => 32,
            ValueType::U16 => 2,
        },
        ty,
        values: &[],
        closed: false,
        status,
    }
}

const fn with_values(
    mut s: FieldSpec,
    values: &'static [(u16, &'static str)],
    closed: bool,
) -> FieldSpec {
    s.values = values;
    s.closed = closed;
    s
}

use Status::{Confirmed as C, Unconfirmed as E};
use ValueType::{Name, U16};

/// The name field of node 38 (digital channels).
pub const NODE_38: [FieldSpec; 1] = [spec(38, "name", 0, Name, C)];
/// The name field of node 39 (analog channels).
pub const NODE_39: [FieldSpec; 1] = [spec(39, "name", 0, Name, C)];
/// The name field of node 704 (contacts).
pub const NODE_704: [FieldSpec; 1] = [spec(704, "name", 4, Name, C)];
/// The fields of node 36 (zone names).
pub const NODE_36: [FieldSpec; 5] = [
    spec(36, "name", 0, Name, C),
    spec(36, "member_count", 0x20, U16, C),
    spec(36, "cache_first_member", 0x22, U16, E),
    with_values(spec(36, "cache_first_kind", 0x24, U16, E), KINDS, true),
    with_values(spec(36, "cache_second_member", 0x26, U16, E), NONE, false),
];
/// The fixed fields of node 35 (zone member lists). The repeated member entries are in [`MEMBER_ENTRIES`].
pub const NODE_35: [FieldSpec; 4] = [
    spec(35, "own_slot", 0, U16, E),
    spec(35, "member_count", 4, U16, C),
    spec(35, "data_bytes", 6, U16, E),
    spec(35, "total_size", 10, U16, E),
];

/// Every declared field of the first family.
pub fn first_family_fields() -> Vec<FieldSpec> {
    [
        &NODE_38[..],
        &NODE_39[..],
        &NODE_704[..],
        &NODE_36[..],
        &NODE_35[..],
    ]
    .concat()
}

/// The field specs of a node in a layout. Only the first family has any.
pub fn field_specs(layout: Option<LayoutId>, node: u16) -> &'static [FieldSpec] {
    if layout != Some(LayoutId::FirstFamily) {
        return &[];
    }
    match node {
        38 => &NODE_38,
        39 => &NODE_39,
        704 => &NODE_704,
        36 => &NODE_36,
        35 => &NODE_35,
        _ => &[],
    }
}

const fn decls<const N: usize>(s: &[FieldSpec; N]) -> [FieldDecl; N] {
    let mut out = [FieldDecl {
        name: "",
        offset: 0,
        len: 0,
    }; N];
    let mut i = 0;
    while i < N {
        out[i] = FieldDecl {
            name: s[i].name,
            offset: s[i].offset,
            len: s[i].width,
        };
        i += 1;
    }
    out
}

static DECL_38: [FieldDecl; 1] = decls(&NODE_38);
static DECL_39: [FieldDecl; 1] = decls(&NODE_39);
static DECL_704: [FieldDecl; 1] = decls(&NODE_704);
static DECL_36: [FieldDecl; 5] = decls(&NODE_36);
static DECL_35: [FieldDecl; 4] = decls(&NODE_35);

/// The fields that the pack declares for a node of a layout: the first family has them for its five deciding
/// nodes, every other layout and node has none, and every byte of such a record is an unknown byte.
pub fn declared_fields(layout: Option<LayoutId>, node: u16) -> &'static [FieldDecl] {
    if layout != Some(LayoutId::FirstFamily) {
        return &[];
    }
    match node {
        38 => &DECL_38,
        39 => &DECL_39,
        704 => &DECL_704,
        36 => &DECL_36,
        35 => &DECL_35,
        _ => &[],
    }
}

/// The member entries of a zone member list (node 35): repeated, 4 bytes each, from `start`. The dictionary of the
/// kit cannot declare a repeated entry of a record that is counted by another node, so they are declared here only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberEntries {
    pub node: u16,
    /// The offset of the first entry in the record.
    pub start: usize,
    /// The width of an entry.
    pub width: usize,
    /// The reference field: offset in the entry, width 2, little endian.
    pub position: Reference,
    /// The kind field: offset in the entry, width 2, little endian. Values: [`KINDS`].
    pub kind_offset: usize,
    pub status: Status,
}

/// What a reference field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    /// A 1-based position in the logical order of the target node.
    LogicalPosition,
    /// A 1-based physical slot of the target node.
    PhysicalSlot,
}

/// A reference field: its target table, what it holds, its first number and its values for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reference {
    pub name: &'static str,
    pub offset: usize,
    pub holds: Holds,
    pub first: u16,
    pub none: &'static [u16],
    /// The target for each value of the kind field: (kind value, target node, name of the table).
    pub targets: &'static [(u16, u16, &'static str)],
}

/// The member entries of node 35.
pub const MEMBER_ENTRIES: MemberEntries = MemberEntries {
    node: 35,
    start: 14,
    width: 4,
    position: Reference {
        name: "position",
        offset: 0,
        holds: Holds::LogicalPosition,
        first: 1,
        none: &[],
        targets: &[(0, 38, "digital_channels"), (1, 39, "analog_channels")],
    },
    kind_offset: 2,
    status: Status::Confirmed,
};

/// The named values of the kind of a member entry.
pub const MEMBER_KINDS: &[(u16, &str)] = KINDS;

/// A decoded field: present with its bytes, or absent when it does not fit entirely into the record.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DecodedField<'a> {
    pub name: &'static str,
    pub offset: usize,
    pub len: usize,
    /// The bytes of the field; none for an absent field. An absent field is not a field of zero bytes.
    pub value: Option<&'a [u8]>,
}

/// The place and the length of the field, never its bytes.
impl fmt::Debug for DecodedField<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DecodedField")
            .field("name", &self.name)
            .field("offset", &self.offset)
            .field("len", &self.len)
            .field("present", &self.value.is_some())
            .finish()
    }
}

/// A run of bytes that no present field explains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub offset: usize,
    pub len: usize,
}

/// A decoded record: its fields in declaration order, and the spans of the unknown bytes. Together they give back
/// every byte of the record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedRecord<'a> {
    pub fields: Vec<DecodedField<'a>>,
    pub unknown: Vec<Span>,
}

/// Decode one record with the declared fields. A field that does not fit entirely into the record is absent (not
/// zero, not partly decoded). The bytes that no present field covers are the unknown spans, in order.
pub fn decode_record<'a>(fields: &[FieldDecl], record: &'a [u8]) -> DecodedRecord<'a> {
    let mut covered = vec![false; record.len()];
    let mut out = Vec::with_capacity(fields.len());
    for f in fields {
        let value = f
            .offset
            .checked_add(f.len)
            .and_then(|end| record.get(f.offset..end));
        if value.is_some() {
            for c in covered.iter_mut().skip(f.offset).take(f.len) {
                *c = true;
            }
        }
        out.push(DecodedField {
            name: f.name,
            offset: f.offset,
            len: f.len,
            value,
        });
    }
    let mut unknown = Vec::new();
    let mut start = None;
    for (i, &c) in covered.iter().enumerate() {
        match (c, start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                unknown.push(Span {
                    offset: s,
                    len: i - s,
                });
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        unknown.push(Span {
            offset: s,
            len: record.len() - s,
        });
    }
    DecodedRecord {
        fields: out,
        unknown,
    }
}
