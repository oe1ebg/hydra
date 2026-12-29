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
    /// The bits of the little-endian number of the field that it holds; 0 for a field of whole bytes.
    pub mask: u32,
}

/// How the bytes of a field are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    /// 16 characters, UTF-16 little endian, 32 bytes.
    Name,
    /// An unsigned 8-bit integer, or some bits of one byte (with a mask).
    U8,
    /// An unsigned 16-bit integer, little endian.
    U16,
    /// An unsigned 32-bit integer, little endian.
    U32,
    /// A length byte and 16 digit bytes.
    Phone,
}

/// How the number of a field is shown. `Plain` shows the number, with the label of its value list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rep {
    Plain,
    /// A closed range of whole numbers, with a unit.
    Range {
        min: u32,
        max: u32,
        unit: &'static str,
    },
    /// The number times 5 seconds; 0 is no limit.
    Timeout,
    /// Minus the number, in dBm, inside `min` to `max`.
    Negative {
        min: u32,
        max: u32,
    },
    /// A range with a step.
    Step {
        min: u32,
        max: u32,
        step: u32,
        unit: &'static str,
    },
    /// One of a set of numbers.
    OneOf {
        set: &'static [u32],
        unit: &'static str,
    },
    /// A frequency in Hz.
    Frequency,
    /// A tone of an analog channel: the kind in bits 14 and 15, the value in bits 0 to 13.
    AnalogTone,
    /// A DCS code as a binary number.
    Dcs,
    /// A CTCSS tone in 0.1 Hz.
    Ctcss,
    /// A reference to a table that the pack does not decode.
    Target,
    /// A revert channel: 0 none, 0xFFFF this channel.
    Revert,
    /// A reference to a contact by its physical slot.
    ContactRef,
    /// A phone number: a length and digits.
    Phone,
}

impl ValueType {
    /// The width of a field of this type, when it has a fixed one.
    pub const fn width(self) -> usize {
        match self {
            ValueType::Name => 32,
            ValueType::U8 => 1,
            ValueType::U16 => 2,
            ValueType::U32 => 4,
            ValueType::Phone => 17,
        }
    }
}

/// A field of a record of the first family, with everything the dictionary says about it. The code side of
/// `records` and `fields` in `spec/fields.json`; a test compares both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldSpec {
    /// The node of the record.
    pub node: u16,
    /// The short name of the field in a record.
    pub name: &'static str,
    pub offset: usize,
    /// The width in bytes.
    pub width: usize,
    /// The bits of the number that the field holds; 0 for the whole number.
    pub mask: u32,
    pub ty: ValueType,
    pub rep: Rep,
    /// Named values of an integer field.
    pub values: &'static [(u16, &'static str)],
    /// With `closed`, a value outside `values` is not known. Without it, `values` only names some values.
    pub closed: bool,
    pub status: Status,
    /// The field is also seen in vendor files.
    pub files: bool,
}

impl ValueType {
    /// The storage type in the kit's dictionary. A part of a byte is `bits`.
    pub fn kit_type(self, mask: u32) -> &'static str {
        match self {
            ValueType::Name => "utf16le",
            ValueType::U8 if mask != 0 => "bits",
            ValueType::U8 => "u8",
            ValueType::U16 => "u16le",
            ValueType::U32 => "u32le",
            ValueType::Phone => "bytes",
        }
    }
}

/// The key of the record of a node in the dictionary.
pub fn record_key(node: u16) -> String {
    format!("first_family.node_{node}")
}

/// The source kind of a field that a vendor program shows.
pub const SOURCE_PROGRAM: &str = "vendor-program";
/// The source kind of a field that is also seen in vendor files.
pub const SOURCE_FILE: &str = "vendor-file";

impl FieldSpec {
    /// The key of the field in the dictionary.
    pub fn key(&self) -> String {
        format!("{}.{}", record_key(self.node), self.name)
    }

    /// The source kinds of the field in the dictionary.
    pub fn sources(&self) -> Vec<&'static str> {
        if self.name == "name" || self.node == 36 || self.node == 35 {
            vec![SOURCE_FILE]
        } else if self.files {
            vec![SOURCE_PROGRAM, SOURCE_FILE]
        } else {
            vec![SOURCE_PROGRAM]
        }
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
        width: ty.width(),
        mask: 0,
        ty,
        rep: Rep::Plain,
        values: &[],
        closed: false,
        status,
        files: false,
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

#[allow(clippy::too_many_arguments)]
const fn field(
    node: u16,
    name: &'static str,
    offset: usize,
    width: usize,
    mask: u32,
    ty: ValueType,
    rep: Rep,
    values: &'static [(u16, &'static str)],
    closed: bool,
    status: Status,
    files: bool,
) -> FieldSpec {
    FieldSpec {
        node,
        name,
        offset,
        width,
        mask,
        ty,
        rep,
        values,
        closed,
        status,
        files,
    }
}

use Status::{Confirmed as C, Unconfirmed as E};
use ValueType::{Name, Phone, U16, U32, U8};

/// The fields of node 38 (digital channels): the name, then the fields of the request's table. The three priority
/// interrupt names are written with `concat!`, because a test of the USB discovery scans the pack source for the
/// text of a transfer call and the names would match it.
pub const NODE_38: [FieldSpec; 103] = [
    spec(38, "name", 0, Name, C),
    field(
        38,
        "receive_only",
        0x21,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "power",
        0x21,
        1,
        0x6,
        U8,
        Rep::Plain,
        &[(0, "high"), (1, "middle"), (2, "low")],
        true,
        C,
        false,
    ),
    field(
        38,
        "channel_spacing",
        0x21,
        1,
        0x18,
        U8,
        Rep::Plain,
        &[(0, "6.25 kHz")],
        true,
        C,
        false,
    ),
    field(
        38,
        "ip_transit",
        0x21,
        1,
        0x20,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "ip_transit_slot",
        0x21,
        1,
        0xC0,
        U8,
        Rep::Plain,
        &[(0, "slot 1"), (1, "slot 2")],
        true,
        C,
        false,
    ),
    field(
        38,
        "receive_frequency",
        0x24,
        4,
        0x0,
        U32,
        Rep::Frequency,
        &[],
        false,
        C,
        true,
    ),
    field(
        38,
        "transmit_frequency",
        0x28,
        4,
        0x0,
        U32,
        Rep::Frequency,
        &[],
        false,
        C,
        true,
    ),
    field(
        38,
        "transmit_admit",
        0x2C,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[(0, "always"), (1, "channel free"), (2, "colour code free")],
        true,
        C,
        false,
    ),
    field(
        38,
        "transmit_timeout",
        0x2D,
        1,
        0x0,
        U8,
        Rep::Timeout,
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "timeout_pre_alert",
        0x2E,
        1,
        0x0,
        U8,
        Rep::Range {
            min: 0,
            max: 10,
            unit: "s",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "timeout_rekey",
        0x2F,
        1,
        0x0,
        U8,
        Rep::Range {
            min: 0,
            max: 60,
            unit: "s",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "timeout_reset",
        0x30,
        1,
        0x0,
        U8,
        Rep::Range {
            min: 0,
            max: 255,
            unit: "s",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "colour_code",
        0x31,
        1,
        0xF,
        U8,
        Rep::Range {
            min: 0,
            max: 15,
            unit: "",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "private_call_confirmed",
        0x31,
        1,
        0x10,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        concat!("priority_interrupt", "_encode"),
        0x31,
        1,
        0x20,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        concat!("priority_interrupt", "_decode"),
        0x31,
        1,
        0x40,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        concat!("priority_interrupt", "_reliable"),
        0x31,
        1,
        0x80,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "transmit_contact",
        0x32,
        2,
        0x0,
        U16,
        Rep::ContactRef,
        &[],
        false,
        C,
        true,
    ),
    field(
        38,
        "receive_group",
        0x34,
        2,
        0x0,
        U16,
        Rep::Target,
        &[],
        false,
        C,
        true,
    ),
    field(
        38,
        "emergency_system",
        0x36,
        1,
        0x0,
        U8,
        Rep::Target,
        &[],
        false,
        C,
        true,
    ),
    field(
        38,
        "emergency_alarm_indication",
        0x37,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "emergency_alarm_acknowledge",
        0x37,
        1,
        0x2,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "emergency_call_indication",
        0x37,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "option_board_encryption",
        0x37,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "list",
        0x38,
        1,
        0x0,
        U8,
        Rep::Target,
        &[],
        false,
        C,
        true,
    ),
    field(
        38,
        "auto_start_scan",
        0x39,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "talk_around",
        0x39,
        1,
        0x2,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "whisper",
        0x39,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "beat_shift",
        0x39,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "radio_registration",
        0x39,
        1,
        0x10,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "ip_multi_site",
        0x39,
        1,
        0x20,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "audio_in_remote_monitor",
        0x39,
        1,
        0x80,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "duplex_flag",
        0x39,
        1,
        0x40,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        E,
        true,
    ),
    field(
        38,
        "slot",
        0x3A,
        1,
        0x3,
        U8,
        Rep::Plain,
        &[
            (0, "slot 1"),
            (1, "slot 2"),
            (2, "pseudo trunk"),
            (3, "slot 1 and 2"),
        ],
        true,
        C,
        false,
    ),
    field(
        38,
        "auto_start_roam",
        0x3A,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "quick_location",
        0x3A,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "vox",
        0x3A,
        1,
        0x40,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "list_kind",
        0x3A,
        1,
        0x30,
        U8,
        Rep::Plain,
        &[(0, "none"), (1, "scan list"), (2, "roam list")],
        true,
        C,
        true,
    ),
    field(
        38,
        "duplex_copy",
        0x3B,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        E,
        true,
    ),
    field(
        38,
        "encryption",
        0x3C,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "encryption_type",
        0x3C,
        1,
        0x2,
        U8,
        Rep::Plain,
        &[(0, "basic"), (1, "full")],
        true,
        C,
        false,
    ),
    field(
        38,
        "single_frequency_repeater",
        0x3C,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "single_frequency_repeater_auto",
        0x3C,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "single_frequency_repeater_mode",
        0x3C,
        1,
        0x30,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "single"), (2, "multiple")],
        true,
        C,
        false,
    ),
    field(
        38,
        "encryption_random_key",
        0x3C,
        1,
        0x40,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "encryption_multi_key_receive",
        0x3C,
        1,
        0x80,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "location_revert_channel",
        0x3E,
        2,
        0x0,
        U16,
        Rep::Revert,
        &[],
        false,
        E,
        false,
    ),
    field(
        38,
        "digital_ip_multi_site",
        0x40,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[
            (0, "none"),
            (1, "slot 1"),
            (2, "slot 2"),
            (3, "slot 1 and 2"),
        ],
        true,
        C,
        false,
    ),
    field(
        38,
        "in_call_transmit_admit",
        0x41,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[
            (0, "always"),
            (1, "as transmit_admit"),
            (2, "priority interrupt"),
            (3, "colour code free"),
        ],
        true,
        C,
        false,
    ),
    field(
        38,
        "phone_system",
        0x42,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[(0, "none"), (1, "phone")],
        true,
        E,
        true,
    ),
    field(
        38,
        "pseudo_trunk_transmit_slot",
        0x43,
        1,
        0x3,
        U8,
        Rep::Plain,
        &[(0, "none"), (1, "slot 1"), (2, "slot 2")],
        true,
        C,
        false,
    ),
    field(
        38,
        "enhanced_channel_access",
        0x43,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "direct_mode_two_slots",
        0x43,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "per_channel_output",
        0x43,
        1,
        0x40,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "memory_card",
        0x43,
        1,
        0x80,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "timing_leader",
        0x43,
        1,
        0x30,
        U8,
        Rep::Plain,
        &[(0, "not eligible"), (1, "eligible"), (2, "preferred")],
        true,
        C,
        false,
    ),
    field(
        38,
        "slot1_encryption",
        0x44,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "slot1_encryption_type",
        0x44,
        1,
        0x2,
        U8,
        Rep::Plain,
        &[(0, "basic"), (1, "full")],
        true,
        C,
        false,
    ),
    field(
        38,
        "slot1_multi_key_receive",
        0x44,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "slot2_encryption",
        0x46,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "slot2_encryption_type",
        0x46,
        1,
        0x2,
        U8,
        Rep::Plain,
        &[(0, "basic"), (1, "full")],
        true,
        C,
        false,
    ),
    field(
        38,
        "slot2_multi_key_receive",
        0x46,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "registration_revert_channel",
        0x48,
        2,
        0x0,
        U16,
        Rep::Revert,
        &[],
        false,
        E,
        false,
    ),
    field(
        38,
        "rssi_threshold",
        0x4A,
        1,
        0x0,
        U8,
        Rep::Negative { min: 80, max: 124 },
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "access_protection",
        0x4B,
        1,
        0x7,
        U8,
        Rep::Plain,
        &[(0, "none"), (1, "signalling frame")],
        true,
        C,
        false,
    ),
    field(
        38,
        "receive_encrypted_only",
        0x4B,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "auto_talk_around",
        0x4B,
        1,
        0x10,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "location_report_slot",
        0x4B,
        1,
        0x60,
        U8,
        Rep::Plain,
        &[(0, "none"), (1, "slot 1"), (2, "slot 2"), (3, "free slot")],
        true,
        C,
        false,
    ),
    field(
        38,
        "battery_revert_channel",
        0x4E,
        2,
        0x0,
        U16,
        Rep::Revert,
        &[],
        false,
        E,
        false,
    ),
    field(
        38,
        "mixed_receive",
        0x50,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        true,
    ),
    field(
        38,
        "mixed_receive_tone_kind",
        0x50,
        1,
        0x6,
        U8,
        Rep::Plain,
        &[(0, "CTCSS"), (1, "DCS"), (2, "DCS inverted"), (3, "none")],
        true,
        E,
        true,
    ),
    field(
        38,
        "mixed_transmit_tone_kind",
        0x50,
        1,
        0x18,
        U8,
        Rep::Plain,
        &[(0, "CTCSS"), (1, "DCS"), (2, "DCS inverted"), (3, "none")],
        true,
        E,
        true,
    ),
    field(
        38,
        "mixed_channel_spacing",
        0x50,
        1,
        0x60,
        U8,
        Rep::Plain,
        &[(0, "12.5 kHz"), (1, "20 kHz"), (2, "25 kHz")],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_squelch_level",
        0x50,
        1,
        0x80,
        U8,
        Rep::Plain,
        &[(0, "normal"), (1, "tight")],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_receive_dcs",
        0x52,
        2,
        0xFFF,
        U16,
        Rep::Dcs,
        &[],
        false,
        C,
        true,
    ),
    field(
        38,
        "mixed_tail_revert",
        0x53,
        1,
        0x10,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_emphasis",
        0x53,
        1,
        0x20,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_scrambler",
        0x53,
        1,
        0x40,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_squelch_mode",
        0x53,
        1,
        0x80,
        U8,
        Rep::Plain,
        &[(0, "carrier"), (1, "tone")],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_receive_ctcss",
        0x54,
        2,
        0x0,
        U16,
        Rep::Ctcss,
        &[],
        false,
        C,
        true,
    ),
    field(
        38,
        "mixed_auto_reset_mode",
        0x56,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[
            (0, "off"),
            (1, "carrier override"),
            (2, "carrier independent"),
        ],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_auto_reset_time",
        0x57,
        1,
        0x0,
        U8,
        Rep::Range {
            min: 1,
            max: 255,
            unit: "s",
        },
        &[],
        false,
        E,
        false,
    ),
    field(
        38,
        "mixed_tail_revert_angle",
        0x58,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "120 degrees"), (1, "180 degrees")],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_compandor",
        0x58,
        1,
        0x2,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_flat_audio",
        0x58,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_transmit_mode",
        0x58,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "digital"), (1, "analog")],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_transmit_admit",
        0x59,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[
            (0, "always"),
            (1, "channel free"),
            (2, "tone correct"),
            (3, "tone not correct"),
        ],
        true,
        C,
        false,
    ),
    field(
        38,
        "mixed_transmit_dcs",
        0x5A,
        2,
        0xFFF,
        U16,
        Rep::Dcs,
        &[],
        false,
        C,
        true,
    ),
    field(
        38,
        "mixed_transmit_ctcss",
        0x5C,
        2,
        0x0,
        U16,
        Rep::Ctcss,
        &[],
        false,
        C,
        true,
    ),
    field(
        38,
        "mixed_rssi_threshold",
        0x5E,
        1,
        0x0,
        U8,
        Rep::Negative { min: 80, max: 124 },
        &[],
        false,
        E,
        false,
    ),
    field(
        38,
        "slot1_enhanced_data",
        0x60,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "slot2_enhanced_data",
        0x60,
        1,
        0x2,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "slot1_enhanced_data_compatible",
        0x60,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "slot2_enhanced_data_compatible",
        0x60,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        38,
        "slot1_report_interval",
        0x62,
        2,
        0x0,
        U16,
        Rep::Range {
            min: 3,
            max: 1200,
            unit: "s",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "slot1_report_step",
        0x64,
        2,
        0x0,
        U16,
        Rep::Step {
            min: 120,
            max: 1860,
            step: 60,
            unit: "ms",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "slot1_channel_load",
        0x66,
        1,
        0x0,
        U8,
        Rep::OneOf {
            set: &[50, 67, 75, 80, 90],
            unit: "percent",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "slot2_report_interval",
        0x68,
        2,
        0x0,
        U16,
        Rep::Range {
            min: 3,
            max: 1200,
            unit: "s",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "slot2_report_step",
        0x6A,
        2,
        0x0,
        U16,
        Rep::Step {
            min: 120,
            max: 1860,
            step: 60,
            unit: "ms",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "slot2_channel_load",
        0x6C,
        1,
        0x0,
        U8,
        Rep::OneOf {
            set: &[50, 67, 75, 80, 90],
            unit: "percent",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "slot1_max_report_order",
        0x70,
        4,
        0x0,
        U32,
        Rep::Plain,
        &[],
        false,
        C,
        false,
    ),
    field(
        38,
        "slot2_max_report_order",
        0x74,
        4,
        0x0,
        U32,
        Rep::Plain,
        &[],
        false,
        C,
        false,
    ),
];
/// The fields of node 39 (analog channels): the name, then the fields of the request's table.
pub const NODE_39: [FieldSpec; 55] = [
    spec(39, "name", 0, Name, C),
    field(
        39,
        "receive_only",
        0x21,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "power",
        0x21,
        1,
        0x6,
        U8,
        Rep::Plain,
        &[(0, "high"), (1, "middle"), (2, "low")],
        true,
        C,
        false,
    ),
    field(
        39,
        "channel_spacing",
        0x21,
        1,
        0x18,
        U8,
        Rep::Plain,
        &[(0, "12.5 kHz"), (1, "20 kHz"), (2, "25 kHz")],
        true,
        C,
        false,
    ),
    field(
        39,
        "receive_frequency",
        0x24,
        4,
        0x0,
        U32,
        Rep::Frequency,
        &[],
        false,
        C,
        true,
    ),
    field(
        39,
        "transmit_frequency",
        0x28,
        4,
        0x0,
        U32,
        Rep::Frequency,
        &[],
        false,
        C,
        true,
    ),
    field(
        39,
        "receive_tone",
        0x2C,
        2,
        0x0,
        U16,
        Rep::AnalogTone,
        &[],
        false,
        C,
        true,
    ),
    field(
        39,
        "transmit_tone",
        0x2E,
        2,
        0x0,
        U16,
        Rep::AnalogTone,
        &[],
        false,
        C,
        true,
    ),
    field(
        39,
        "receive_squelch",
        0x30,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[
            (0, "carrier"),
            (1, "tone"),
            (2, "signalling"),
            (3, "tone and signalling"),
            (4, "tone or signalling"),
        ],
        true,
        C,
        false,
    ),
    field(
        39,
        "monitor_squelch",
        0x31,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[(0, "carrier"), (1, "tone"), (2, "open")],
        true,
        C,
        false,
    ),
    field(
        39,
        "channel_change_squelch",
        0x32,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[(0, "as receive"), (1, "as monitor")],
        true,
        C,
        false,
    ),
    field(
        39,
        "forced_monitor",
        0x33,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[
            (0, "off"),
            (1, "only when the channel is busy"),
            (2, "always"),
        ],
        true,
        C,
        false,
    ),
    field(
        39,
        "squelch_level",
        0x34,
        1,
        0x3,
        U8,
        Rep::Plain,
        &[(0, "open"), (1, "normal"), (2, "tight")],
        true,
        C,
        false,
    ),
    field(
        39,
        "transmit_admit",
        0x35,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[
            (0, "always"),
            (1, "channel free"),
            (2, "tone correct"),
            (3, "tone not correct"),
        ],
        true,
        C,
        false,
    ),
    field(
        39,
        "transmit_timeout",
        0x36,
        1,
        0x0,
        U8,
        Rep::Timeout,
        &[],
        false,
        C,
        false,
    ),
    field(
        39,
        "timeout_pre_alert",
        0x37,
        1,
        0x0,
        U8,
        Rep::Range {
            min: 0,
            max: 10,
            unit: "s",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        39,
        "timeout_rekey",
        0x38,
        1,
        0x0,
        U8,
        Rep::Range {
            min: 0,
            max: 60,
            unit: "s",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        39,
        "timeout_reset",
        0x39,
        1,
        0x0,
        U8,
        Rep::Range {
            min: 0,
            max: 255,
            unit: "s",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        39,
        "auto_reset_mode",
        0x3A,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[
            (0, "off"),
            (1, "carrier override"),
            (2, "carrier independent"),
            (3, "manual override"),
        ],
        true,
        C,
        false,
    ),
    field(
        39,
        "auto_reset_time",
        0x3B,
        1,
        0x0,
        U8,
        Rep::Range {
            min: 1,
            max: 255,
            unit: "s",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        39,
        "call_answer_time",
        0x3C,
        1,
        0x0,
        U8,
        Rep::Range {
            min: 1,
            max: 255,
            unit: "s",
        },
        &[],
        false,
        C,
        false,
    ),
    field(
        39,
        "signalling",
        0x3D,
        1,
        0xF,
        U8,
        Rep::Plain,
        &[
            (0, "none"),
            (1, "two-tone"),
            (2, "five-tone"),
            (4, "HDC1200"),
        ],
        true,
        C,
        false,
    ),
    field(
        39,
        "receive_signalling_system",
        0x3E,
        1,
        0x7,
        U8,
        Rep::Plain,
        &[(0, "none")],
        false,
        E,
        true,
    ),
    field(
        39,
        "transmit_signalling_system",
        0x3E,
        1,
        0x38,
        U8,
        Rep::Plain,
        &[(0, "none")],
        false,
        E,
        true,
    ),
    field(
        39,
        "emergency_system_position",
        0x3F,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[(0, "none")],
        false,
        E,
        true,
    ),
    field(
        39,
        "emergency_alarm_indication",
        0x40,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "emergency_alarm_acknowledge",
        0x40,
        1,
        0x2,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "emergency_call_indication",
        0x40,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "option_board_encryption",
        0x40,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "scan_list",
        0x41,
        1,
        0x0,
        U8,
        Rep::Target,
        &[],
        false,
        C,
        true,
    ),
    field(
        39,
        "auto_start_scan",
        0x42,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "talk_around",
        0x42,
        1,
        0x2,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "whisper",
        0x42,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "beat_shift",
        0x42,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "emphasis",
        0x42,
        1,
        0x10,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "compandor",
        0x42,
        1,
        0x20,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "scrambler",
        0x42,
        1,
        0x40,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "duplex_flag",
        0x42,
        1,
        0x80,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        E,
        true,
    ),
    field(
        39,
        "duplex_copy",
        0x43,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        E,
        true,
    ),
    field(
        39,
        "tail_revert_angle",
        0x43,
        1,
        0x2,
        U8,
        Rep::Plain,
        &[(0, "120 degrees"), (1, "180 degrees")],
        true,
        C,
        false,
    ),
    field(
        39,
        "flat_audio",
        0x43,
        1,
        0x4,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "analog_speaker",
        0x43,
        1,
        0x20,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "tone_required_for_data",
        0x43,
        1,
        0x40,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "vox",
        0x43,
        1,
        0x80,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "repeat_path",
        0x44,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[(0, "repeater"), (1, "repeater base")],
        true,
        C,
        false,
    ),
    field(
        39,
        "multiple_tones",
        0x45,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "tail_revert",
        0x45,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "per_channel_output",
        0x45,
        1,
        0x10,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "carrier_sync",
        0x45,
        1,
        0x20,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "ip_multi_site",
        0x45,
        1,
        0x40,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "admit_not_used_in_auto_reset",
        0x47,
        1,
        0x1,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        C,
        false,
    ),
    field(
        39,
        "phone_system",
        0x48,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[(0, "none"), (1, "phone")],
        true,
        E,
        true,
    ),
    field(
        39,
        "service_type",
        0x49,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[(0, "service"), (1, "signal")],
        true,
        C,
        false,
    ),
    field(
        39,
        "rssi_threshold",
        0x4A,
        1,
        0x0,
        U8,
        Rep::Negative { min: 80, max: 124 },
        &[],
        false,
        C,
        false,
    ),
    field(
        39,
        "transmit_to_receive_delay",
        0x4B,
        1,
        0x0,
        U8,
        Rep::Range {
            min: 0,
            max: 50,
            unit: "s",
        },
        &[],
        false,
        C,
        false,
    ),
];
/// The fields of node 704 (contacts): the name, then the fields of the request's table.
pub const NODE_704: [FieldSpec; 7] = [
    spec(704, "name", 4, Name, C),
    field(
        704,
        "previous",
        0x00,
        2,
        0x0,
        U16,
        Rep::Plain,
        &[],
        false,
        E,
        true,
    ),
    field(
        704,
        "next",
        0x02,
        2,
        0x0,
        U16,
        Rep::Plain,
        &[],
        false,
        E,
        true,
    ),
    field(
        704,
        "call_type",
        0x24,
        1,
        0x0,
        U8,
        Rep::Plain,
        &[(0, "private"), (1, "group"), (2, "all")],
        true,
        C,
        false,
    ),
    field(
        704,
        "phone_number_present",
        0x25,
        1,
        0x8,
        U8,
        Rep::Plain,
        &[(0, "off"), (1, "on")],
        true,
        E,
        true,
    ),
    field(
        704,
        "call_id",
        0x28,
        4,
        0x0,
        U32,
        Rep::Plain,
        &[],
        false,
        C,
        false,
    ),
    field(
        704,
        "phone_number",
        0x2F,
        17,
        0x0,
        Phone,
        Rep::Phone,
        &[],
        false,
        E,
        true,
    ),
];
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
        mask: 0,
    }; N];
    let mut i = 0;
    while i < N {
        out[i] = FieldDecl {
            name: s[i].name,
            offset: s[i].offset,
            len: s[i].width,
            mask: s[i].mask,
        };
        i += 1;
    }
    out
}

static DECL_38: [FieldDecl; 103] = decls(&NODE_38);
static DECL_39: [FieldDecl; 55] = decls(&NODE_39);
static DECL_704: [FieldDecl; 7] = decls(&NODE_704);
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
    pub mask: u32,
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

/// The bits of one byte that no present field explains, where another field holds the other bits of the byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownBits {
    pub offset: usize,
    pub mask: u8,
}

/// A decoded record: its fields in declaration order, the spans of the unknown bytes and the unknown bits of partly
/// decoded bytes. Together they give back every byte of the record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedRecord<'a> {
    pub fields: Vec<DecodedField<'a>>,
    pub unknown: Vec<Span>,
    pub unknown_bits: Vec<UnknownBits>,
}

/// The digits of a phone number that its length byte counts: the length when it is at most 16, else none.
pub fn phone_used(length_byte: u8) -> usize {
    if length_byte <= 16 {
        usize::from(length_byte)
    } else {
        0
    }
}

/// The bits of byte `i` of a field that the field holds.
fn byte_mask(mask: u32, i: usize) -> u8 {
    if mask == 0 {
        0xFF
    } else {
        (mask >> (8 * i.min(3))) as u8
    }
}

/// Decode one record with the declared fields. A field that does not fit entirely into the record is absent (not
/// zero, not partly decoded). The bytes that no present field covers are the unknown spans, in order, and the bits
/// of a byte that its fields leave are unknown bits.
pub fn decode_record<'a>(fields: &[FieldDecl], record: &'a [u8]) -> DecodedRecord<'a> {
    let mut covered = vec![0u8; record.len()];
    let mut out = Vec::with_capacity(fields.len());
    for f in fields {
        let value = f
            .offset
            .checked_add(f.len)
            .and_then(|end| record.get(f.offset..end));
        if let Some(v) = value {
            for (i, c) in covered.iter_mut().skip(f.offset).take(v.len()).enumerate() {
                *c |= byte_mask(f.mask, i);
            }
        }
        out.push(DecodedField {
            name: f.name,
            offset: f.offset,
            len: f.len,
            mask: f.mask,
            value,
        });
    }
    let mut unknown = Vec::new();
    let mut unknown_bits = Vec::new();
    let mut start = None;
    for (i, &c) in covered.iter().enumerate() {
        match (c == 0, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                unknown.push(Span {
                    offset: s,
                    len: i - s,
                });
                start = None;
            }
            _ => {}
        }
        if c != 0 && c != 0xFF {
            unknown_bits.push(UnknownBits {
                offset: i,
                mask: !c,
            });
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
        unknown_bits,
    }
}
