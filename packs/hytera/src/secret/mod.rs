//! Secret and private ranges (capability `secret-data`). The pack declares the ranges that hold secret or private
//! data, computes them for an image from its directory, and hides them in every output.
//!
//! The kit declares secret regions at fixed offsets of a format. Most ranges here are relative to a node, and the
//! place of a node comes from the directory, which is the pack's own format. So the pack computes the ranges
//! itself and uses the kit's redaction marker and unknown-bytes entries for the output. The one fixed range, in the
//! image header, is also a secret region of `spec/fields.json`.
//!
//! The module works on byte buffers only and never panics. It never changes the image.

pub mod render;

use crate::image::{Directory, Node};
use crate::layout::{LayoutId, Status};

/// The class of a hidden range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// A password.
    Password,
    /// Key material.
    Key,
    /// Data that identifies a radio or its owner.
    Identity,
    /// Other private data: call logs, messages, and values without a confirmed meaning.
    Private,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Class::Password => "password",
            Class::Key => "key",
            Class::Identity => "identity",
            Class::Private => "private",
        }
    }
}

/// The layouts a span is declared for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The first family, the older family and both older variants.
    Both,
    /// The first family only.
    FirstFamily,
}

impl Scope {
    fn applies(self, layout: LayoutId) -> bool {
        match self {
            Scope::Both => true,
            Scope::FirstFamily => layout == LayoutId::FirstFamily,
        }
    }
}

/// A whole node: all its record data is hidden, in every layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WholeNode {
    pub node: u16,
    pub class: Class,
    pub status: Status,
}

/// A span inside a node, measured from the start of the record data of the node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub node: u16,
    pub offset: u64,
    pub len: u64,
    pub class: Class,
    pub status: Status,
    pub scope: Scope,
}

/// The one range at a fixed image offset: the serial number in the image header. It ends before 0xC8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderRange {
    pub offset: u64,
    pub len: u64,
    pub class: Class,
    pub status: Status,
}

const fn whole(node: u16, class: Class, status: Status) -> WholeNode {
    WholeNode {
        node,
        class,
        status,
    }
}

const fn span(
    node: u16,
    offset: u64,
    len: u64,
    class: Class,
    status: Status,
    scope: Scope,
) -> Span {
    Span {
        node,
        offset,
        len,
        class,
        status,
        scope,
    }
}

use Class::{Identity, Key, Password, Private};
use Status::{Confirmed, Unconfirmed};

/// The whole nodes. The classes and the statuses are those of the request. For nodes 166 to 169 the place and the
/// length are confirmed, but the content was not seen, so their status is unconfirmed.
///
/// The older family has no node 605 and, in its oldest series, no node 265: an absent node gives no
/// range and no finding. Node 1 and node 124 are hidden as a whole in every layout. Node 161 is hidden as a whole
/// in place of a span. Node 40 holds the radio id (unconfirmed). Nodes 67, 91, 508, 521 and 523 can hold copies of
/// hidden values (the owner's decision of 2026-12-27); node 508 is hidden as a whole in place of a span.
pub const WHOLE_NODES: &[WholeNode] = &[
    whole(1, Identity, Unconfirmed),
    whole(8, Password, Confirmed),
    whole(40, Identity, Unconfirmed),
    whole(67, Private, Unconfirmed),
    whole(85, Private, Unconfirmed),
    whole(91, Private, Unconfirmed),
    whole(101, Private, Confirmed),
    whole(102, Private, Confirmed),
    whole(103, Private, Confirmed),
    whole(104, Private, Confirmed),
    whole(105, Private, Confirmed),
    whole(107, Private, Confirmed),
    whole(114, Key, Confirmed),
    whole(115, Key, Confirmed),
    whole(124, Private, Unconfirmed),
    whole(135, Key, Unconfirmed),
    whole(161, Private, Unconfirmed),
    whole(166, Private, Unconfirmed),
    whole(167, Private, Unconfirmed),
    whole(168, Private, Unconfirmed),
    whole(169, Private, Unconfirmed),
    whole(174, Key, Unconfirmed),
    whole(265, Identity, Unconfirmed),
    whole(508, Private, Unconfirmed),
    whole(521, Private, Unconfirmed),
    whole(523, Private, Unconfirmed),
    whole(563, Key, Unconfirmed),
    whole(569, Key, Unconfirmed),
    whole(576, Key, Unconfirmed),
    whole(605, Key, Unconfirmed),
];

/// The spans. No password span is declared for the older family or its variants: the place of their default
/// passwords is not known.
pub const SPANS: &[Span] = &[
    span(1, 0x34, 176, Identity, Confirmed, Scope::Both),
    span(1, 0x358, 32, Password, Confirmed, Scope::FirstFamily),
    span(1, 0x3C8, 32, Password, Confirmed, Scope::FirstFamily),
    span(84, 0x11, 3, Identity, Unconfirmed, Scope::Both),
    span(799, 0x10, 6, Identity, Confirmed, Scope::FirstFamily),
];

/// The serial number in the image header.
pub const HEADER_RANGES: &[HeaderRange] = &[HeaderRange {
    offset: 0x5C,
    len: 16,
    class: Identity,
    status: Confirmed,
}];

/// The place of a hidden range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Header,
    Node { module: u8, node: u16 },
}

/// A hidden range of an image: its class, its place, and its position and length in the image. It never holds the
/// content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hidden {
    pub position: u64,
    pub length: u64,
    pub class: Class,
    pub place: Place,
    pub status: Status,
}

/// The two ids of a node: the one of the node table and the one of the node header. Damage can hit one of them, so
/// a node is a listed node when either id is listed.
fn ids(n: &Node<'_>) -> [u16; 2] {
    [n.table_id, n.header_id]
}

/// The two ids of the node differ and one of them is listed: the node is hidden as a whole, and the output says so.
pub fn is_mismatch(n: &Node<'_>) -> bool {
    n.table_id != n.header_id
        && (WHOLE_NODES.iter().any(|w| ids(n).contains(&w.node))
            || SPANS.iter().any(|s| ids(n).contains(&s.node)))
}

/// Compute the hidden ranges of an image from its directory and its layout (none: not known). Whole-node ranges
/// apply in every layout. A span applies when the layout is one it is declared for. In a node that ends inside
/// the span, the range is the part of the span that exists. When the layout is not known, or the two ids of a node
/// differ, a node that holds a declared span is hidden as a whole. A range names the node by its id in the node table
/// and covers only the bytes inside the image. The result is sorted by position.
pub fn hidden_ranges(dir: &Directory<'_>, layout: Option<LayoutId>) -> Vec<Hidden> {
    let mut out = Vec::new();
    for h in HEADER_RANGES {
        out.push(Hidden {
            position: h.offset,
            length: h.len,
            class: h.class,
            place: Place::Header,
            status: h.status,
        });
    }
    for m in &dir.modules {
        for n in &m.nodes {
            let place = Place::Node {
                module: m.id,
                node: n.table_id,
            };
            let inside = n.data.len() as u64;
            let mut push = |offset: u64, len: u64, class: Class, status: Status| {
                let len = len.min(inside.saturating_sub(offset));
                if len > 0 {
                    out.push(Hidden {
                        position: n.data_position.saturating_add(offset),
                        length: len,
                        class,
                        place,
                        status,
                    });
                }
            };
            let mut listed = false;
            for w in WHOLE_NODES.iter().filter(|w| ids(n).contains(&w.node)) {
                push(0, inside, w.class, w.status);
                listed = true;
            }
            let mut spans = SPANS.iter().filter(|s| ids(n).contains(&s.node));
            match layout {
                Some(l) if n.table_id == n.header_id => {
                    for s in spans {
                        if s.scope.applies(l) {
                            push(s.offset, s.len, s.class, s.status);
                        }
                    }
                }
                _ if !listed => {
                    if let Some(s) = spans.next() {
                        push(0, inside, s.class, s.status);
                    }
                }
                _ => {}
            }
        }
    }
    out.sort();
    out
}
