//! The directory inside an image (capability `image-directory`): header, modules, nodes, records with
//! their class, and position resolution. It works on byte buffers only and never interprets the content of a record.
//!
//! The reader never panics: every read goes through a checked slice, and every address is computed in `u64`.
//! An inconsistent directory gives findings and the rest is still read. Record bytes are borrowed from the image, and
//! the record limit bounds the memory and the work for nodes that overlap or have records of zero length.

use std::collections::HashSet;
use std::fmt;

/// Length of the image header; the module table position sits at its end.
pub const HEADER_LEN: usize = 0xC8;
/// Length of a module header.
pub const MODULE_HEADER_LEN: u64 = 20;
/// Length of a node header.
pub const NODE_HEADER_LEN: u64 = 22;
/// Size of an entry of the module table, of the node table and of the entry table.
const MODULE_ENTRY: u64 = 5;
const NODE_ENTRY: u64 = 6;
const LIVE_ENTRY: u64 = 6;
/// The record limit is this value plus twice the image length. Nodes that do not overlap and have records of one
/// byte or more never reach it.
const RECORD_LIMIT_BASE: u64 = 0x1_0000;

/// The record limit of an image of `len` bytes. The output of `secret::render` has the same limit for the bytes that
/// no record holds.
pub(crate) fn record_limit(len: usize) -> u64 {
    RECORD_LIMIT_BASE + 2 * len as u64
}

/// The values of the image header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Module count: bits 1 to 3 of byte 0.
    pub module_count: u8,
    /// Bit 0 of byte 0, not interpreted (its meaning is unconfirmed).
    pub raw_bit0: bool,
    /// Bit 0 of byte 1: true is the wide format.
    pub wide: bool,
    /// Position of the module table, counted from byte 0 of the image.
    pub module_table_position: u32,
}

/// Why the directory of a buffer is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirectoryError {
    /// The buffer is shorter than the image header.
    TooShort,
    /// There is no ASCII RCDB at bytes 2 to 5.
    NotAnImage,
    /// The narrow directory format is known but not decoded.
    FormatNotSupported(Header),
}

impl DirectoryError {
    /// A stable name of the reason.
    pub fn reason(&self) -> &'static str {
        match self {
            DirectoryError::TooShort => "too_short",
            DirectoryError::NotAnImage => "not_an_image",
            DirectoryError::FormatNotSupported(_) => "format_not_supported",
        }
    }
}

/// The kind of an inconsistency of the directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingKind {
    ModuleTableEnd,
    ModuleTableOutside,
    ModuleOutsideImage,
    NodeTableOutside,
    NodeHeaderOutside,
    NodeOutsideModuleData,
    NodeDataOutsideImage,
    LengthNotDivisible,
    EmptyCountWithData,
    ModuleIdMismatch,
    ModuleIdDuplicate,
    NodeIdDuplicate,
    LiveCountExceedsRecords,
    EntryTableOutside,
    EntryIndexOutOfRange,
    EntryIndexDuplicate,
    EntryOffsetWrong,
    RecordLimit,
}

impl FindingKind {
    /// A stable name of the kind.
    pub fn name(self) -> &'static str {
        match self {
            FindingKind::ModuleTableEnd => "module_table_end",
            FindingKind::ModuleTableOutside => "module_table_outside",
            FindingKind::ModuleOutsideImage => "module_outside_image",
            FindingKind::NodeTableOutside => "node_table_outside",
            FindingKind::NodeHeaderOutside => "node_header_outside",
            FindingKind::NodeOutsideModuleData => "node_outside_module_data",
            FindingKind::NodeDataOutsideImage => "node_data_outside_image",
            FindingKind::LengthNotDivisible => "length_not_divisible",
            FindingKind::EmptyCountWithData => "empty_count_with_data",
            FindingKind::ModuleIdMismatch => "module_id_mismatch",
            FindingKind::ModuleIdDuplicate => "module_id_duplicate",
            FindingKind::NodeIdDuplicate => "node_id_duplicate",
            FindingKind::LiveCountExceedsRecords => "live_count_exceeds_records",
            FindingKind::EntryTableOutside => "entry_table_outside",
            FindingKind::EntryIndexOutOfRange => "entry_index_out_of_range",
            FindingKind::EntryIndexDuplicate => "entry_index_duplicate",
            FindingKind::EntryOffsetWrong => "entry_offset_wrong",
            FindingKind::RecordLimit => "record_limit",
        }
    }
}

/// One inconsistency: its kind, and the module id and node id where one applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub kind: FindingKind,
    pub module: Option<u8>,
    pub node: Option<u16>,
}

/// The class of a record. A blank record has only 0x00 bytes or only 0xFF bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordClass {
    /// One of the first k entries of the entry table names it. It can be blank.
    Live,
    /// Not live, with content, in a node with k above 0.
    Stale,
    /// Not live and blank.
    Empty,
    /// With content, in a node with k = 0: the checked files do not tell if it is fixed data, a leftover or live.
    Unlisted,
}

/// One record of a node, with its bytes unchanged. It is always a whole record.
#[derive(Clone, PartialEq, Eq)]
pub struct Record<'a> {
    /// Physical index, 0-based.
    pub index: usize,
    pub class: RecordClass,
    pub bytes: &'a [u8],
}

/// The length of the record, never its bytes.
impl fmt::Debug for Record<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Record")
            .field("index", &self.index)
            .field("class", &self.class)
            .field("bytes", &format_args!("{} bytes", self.bytes.len()))
            .finish()
    }
}

/// A live record: its 1-based logical position and its physical index (0-based).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveRecord {
    pub logical: usize,
    pub physical: usize,
}

/// One node of a module.
#[derive(Clone, PartialEq, Eq)]
pub struct Node<'a> {
    /// The id of the module that holds the node (the id of the module table).
    pub module_id: u8,
    /// The node id of the node table.
    pub table_id: u16,
    /// The node id of the node header (a difference gives no finding).
    pub header_id: u16,
    /// N: the record count, 11 bits.
    pub record_count: u16,
    /// L: the data length.
    pub data_len: u32,
    /// L divided by N; none when N = 0 or when L does not divide by N.
    pub record_len: Option<u32>,
    /// The sub-node flag, bit 31 of the first dword, not interpreted further.
    pub sub_nodes: bool,
    /// k: the live count.
    pub live_count: u16,
    /// Position of the node header in the image.
    pub position: u64,
    /// Position of the record data in the image.
    pub data_position: u64,
    /// The first dword of the header, unchanged (it holds the id, N and the flag).
    pub raw_dword0: u32,
    /// The u32 at +0x04, unchanged.
    pub raw_04: u32,
    /// The u32 at +0x06, unchanged (unconfirmed: always 0x20).
    pub raw_06: u32,
    /// The u32 at +0x0A, unchanged (unconfirmed: many nodes share it).
    pub raw_0a: u32,
    /// The live records in logical order.
    pub live: Vec<LiveRecord>,
    /// The records in physical order, each one whole. It is empty when the record length is not defined or the record
    /// limit is reached, and it has fewer than N records when the data passes the image end.
    pub records: Vec<Record<'a>>,
    /// The record data as far as it lies inside the image, also when no records are given.
    pub data: &'a [u8],
    /// The bytes of the entry slots after the first k (all slots when k = 0), as far as they lie inside the image, unchecked.
    pub entry_slots_raw: &'a [u8],
}

/// The directory values and the lengths of the data, never record bytes or entry slots. The raw header words are left
/// out.
impl fmt::Debug for Node<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Node")
            .field("module_id", &self.module_id)
            .field("table_id", &self.table_id)
            .field("header_id", &self.header_id)
            .field("record_count", &self.record_count)
            .field("data_len", &self.data_len)
            .field("record_len", &self.record_len)
            .field("sub_nodes", &self.sub_nodes)
            .field("live_count", &self.live_count)
            .field("position", &self.position)
            .field("data_position", &self.data_position)
            .field("live", &self.live)
            .field("records", &self.records)
            .field("data", &format_args!("{} bytes", self.data.len()))
            .field(
                "entry_slots_raw",
                &format_args!("{} bytes", self.entry_slots_raw.len()),
            )
            .finish_non_exhaustive()
    }
}

impl<'a> Node<'a> {
    /// The physical index (0-based) of the 1-based logical position `n`; none for 0 and out of range.
    pub fn resolve_logical(&self, n: usize) -> Option<usize> {
        if n == 0 {
            return None;
        }
        self.live
            .iter()
            .find(|l| l.logical == n)
            .map(|l| l.physical)
    }

    /// The record of the 1-based physical slot `s`; none for 0, out of range and a record that is not given.
    pub fn resolve_physical(&self, s: usize) -> Option<&Record<'a>> {
        if s == 0 {
            return None;
        }
        self.records.get(s - 1)
    }
}

/// One module of the image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module<'a> {
    /// The id of the module table.
    pub id: u8,
    /// The id of the module header (bits 5 to 7 of its first byte).
    pub header_id: u8,
    /// Position of the module header in the image.
    pub position: u64,
    /// The node count of the module header.
    pub node_count: u16,
    /// The length of the node data.
    pub node_data_len: u32,
    /// The module header dword 0, unchanged.
    pub raw_dword0: u32,
    /// Module header bytes 4 to 11, unchanged.
    pub raw_4_12: [u8; 8],
    /// The nodes in the order of the node table.
    pub nodes: Vec<Node<'a>>,
}

/// The directory of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directory<'a> {
    pub header: Header,
    /// The modules in the order of the module table.
    pub modules: Vec<Module<'a>>,
    pub findings: Vec<Finding>,
}

fn u16_at(b: &[u8], pos: u64) -> Option<u16> {
    let p = usize::try_from(pos).ok()?;
    let s = b.get(p..p.checked_add(2)?)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn u32_at(b: &[u8], pos: u64) -> Option<u32> {
    let p = usize::try_from(pos).ok()?;
    let s = b.get(p..p.checked_add(4)?)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn slice_at(b: &[u8], pos: u64, len: u64) -> Option<&[u8]> {
    let p = usize::try_from(pos).ok()?;
    let e = usize::try_from(pos.checked_add(len)?).ok()?;
    b.get(p..e)
}

/// Read the image header.
pub fn read_header(bytes: &[u8]) -> Result<Header, DirectoryError> {
    if bytes.len() < HEADER_LEN {
        return Err(DirectoryError::TooShort);
    }
    if &bytes[2..6] != b"RCDB" {
        return Err(DirectoryError::NotAnImage);
    }
    Ok(Header {
        module_count: (bytes[0] >> 1) & 7,
        raw_bit0: bytes[0] & 1 == 1,
        wide: bytes[1] & 1 == 1,
        module_table_position: u32_at(bytes, 0xC4).ok_or(DirectoryError::TooShort)?,
    })
}

/// Read the directory of an image. The reader checks the header and the format, then reads every module and
/// node it can; what is not consistent gives a finding.
pub fn read_directory(bytes: &[u8]) -> Result<Directory<'_>, DirectoryError> {
    let header = read_header(bytes)?;
    if !header.wide {
        return Err(DirectoryError::FormatNotSupported(header));
    }
    let len = bytes.len() as u64;
    let mut findings = Vec::new();
    let mut modules = Vec::new();
    let count = u64::from(header.module_count);
    let table = u64::from(header.module_table_position);
    let table_end = table + MODULE_ENTRY * count;
    let table_inside = table >= HEADER_LEN as u64 && table_end <= len;
    if !table_inside {
        findings.push(Finding {
            kind: FindingKind::ModuleTableOutside,
            module: None,
            node: None,
        });
    } else if table_end != len {
        findings.push(Finding {
            kind: FindingKind::ModuleTableEnd,
            module: None,
            node: None,
        });
    }
    let mut budget = record_limit(bytes.len());
    let mut seen_modules = HashSet::new();
    if table >= HEADER_LEN as u64 {
        for i in 0..count {
            let pos = table + MODULE_ENTRY * i;
            let (Some(slice), Some(offset)) = (slice_at(bytes, pos, 1), u32_at(bytes, pos + 1))
            else {
                break;
            };
            let id = slice[0];
            if !seen_modules.insert(id) {
                findings.push(Finding {
                    kind: FindingKind::ModuleIdDuplicate,
                    module: Some(id),
                    node: None,
                });
            }
            let start = HEADER_LEN as u64 + u64::from(offset);
            if let Some(m) = read_module(bytes, id, start, &mut budget, &mut findings) {
                modules.push(m);
            }
        }
    }
    Ok(Directory {
        header,
        modules,
        findings,
    })
}

fn push(findings: &mut Vec<Finding>, kind: FindingKind, module: u8, node: Option<u16>) {
    findings.push(Finding {
        kind,
        module: Some(module),
        node,
    });
}

fn read_module<'a>(
    bytes: &'a [u8],
    id: u8,
    start: u64,
    budget: &mut u64,
    findings: &mut Vec<Finding>,
) -> Option<Module<'a>> {
    let len = bytes.len() as u64;
    let Some(head) = slice_at(bytes, start, MODULE_HEADER_LEN) else {
        push(findings, FindingKind::ModuleOutsideImage, id, None);
        return None;
    };
    let dword0 = u32_at(head, 0)?;
    let header_id = (head[0] >> 5) & 7;
    let node_count = ((dword0 >> 16) & 0x7FF) as u16;
    let data_len = u32_at(head, 12)?;
    let table_rel = u64::from(u32_at(head, 16)?);
    let mut raw_4_12 = [0u8; 8];
    raw_4_12.copy_from_slice(&head[4..12]);
    if header_id != id {
        push(findings, FindingKind::ModuleIdMismatch, id, None);
    }
    let mut module = Module {
        id,
        header_id,
        position: start,
        node_count,
        node_data_len: data_len,
        raw_dword0: dword0,
        raw_4_12,
        nodes: Vec::new(),
    };
    let ntable = start + table_rel;
    if ntable + NODE_ENTRY * u64::from(node_count) > len {
        push(findings, FindingKind::NodeTableOutside, id, None);
        return Some(module);
    }
    let data_start = start + MODULE_HEADER_LEN;
    let data_end = data_start + u64::from(data_len);
    let mut seen_nodes = HashSet::new();
    for j in 0..u64::from(node_count) {
        let epos = ntable + NODE_ENTRY * j;
        let (Some(table_id), Some(off)) = (u16_at(bytes, epos), u32_at(bytes, epos + 2)) else {
            break;
        };
        let node_start = data_start + u64::from(off);
        if !seen_nodes.insert(table_id) {
            push(findings, FindingKind::NodeIdDuplicate, id, Some(table_id));
        }
        if let Some(n) = read_node(bytes, id, table_id, node_start, data_end, budget, findings) {
            module.nodes.push(n);
        }
    }
    Some(module)
}

fn read_node<'a>(
    bytes: &'a [u8],
    module: u8,
    table_id: u16,
    start: u64,
    data_end: u64,
    budget: &mut u64,
    findings: &mut Vec<Finding>,
) -> Option<Node<'a>> {
    let len = bytes.len() as u64;
    let mut find = |kind| push(findings, kind, module, Some(table_id));
    let Some(head) = slice_at(bytes, start, NODE_HEADER_LEN) else {
        find(FindingKind::NodeHeaderOutside);
        return None;
    };
    if start + NODE_HEADER_LEN > data_end {
        find(FindingKind::NodeOutsideModuleData);
    }
    let dword0 = u32_at(head, 0)?;
    let raw_04 = u32_at(head, 4)?;
    let n = (dword0 >> 16) & 0x7FF;
    let k = raw_04 & 0x7FF;
    let l = u32_at(head, 14)?;
    let entry_off = u64::from(u32_at(head, 18)?);
    let data_pos = start + NODE_HEADER_LEN;
    let data = slice_at(bytes, data_pos, u64::from(l).min(len - data_pos))?;
    let mut node = Node {
        module_id: module,
        table_id,
        header_id: (dword0 & 0x7FF) as u16,
        record_count: n as u16,
        data_len: l,
        record_len: None,
        sub_nodes: dword0 >> 31 == 1,
        live_count: k as u16,
        position: start,
        data_position: data_pos,
        raw_dword0: dword0,
        raw_04,
        raw_06: u32_at(head, 6)?,
        raw_0a: u32_at(head, 10)?,
        live: Vec::new(),
        records: Vec::new(),
        data,
        entry_slots_raw: &[],
    };
    if (data.len() as u64) < u64::from(l) {
        find(FindingKind::NodeDataOutsideImage);
    }
    if k > n {
        find(FindingKind::LiveCountExceedsRecords);
    }
    if n == 0 {
        if l > 0 {
            find(FindingKind::EmptyCountWithData);
        }
        return Some(node);
    }
    if l % n != 0 {
        find(FindingKind::LengthNotDivisible);
        return Some(node);
    }
    let rl = l / n;
    node.record_len = Some(rl);
    let cost = NODE_HEADER_LEN + (data.len() as u64).max(u64::from(n)) + LIVE_ENTRY * u64::from(k);
    let Some(left) = budget.checked_sub(cost) else {
        find(FindingKind::RecordLimit);
        return Some(node);
    };
    *budget = left;
    let count = n as usize;
    let mut is_live = vec![false; count];
    if k <= n {
        let table = start + entry_off;
        let used = LIVE_ENTRY * u64::from(k);
        // with k = 0 no entry is read, but the table must still start inside the image
        if let Some(entries) = slice_at(bytes, table, used).filter(|_| table < len) {
            let (mut range, mut dup, mut off) = (false, false, false);
            for e in 0..u64::from(k) {
                let physical = usize::from(u16_at(entries, LIVE_ENTRY * e)?);
                let offset = u64::from(u32_at(entries, LIVE_ENTRY * e + 2)?);
                match is_live.get_mut(physical) {
                    None => range = true,
                    Some(true) => dup = true,
                    Some(seen) => {
                        *seen = true;
                        off |= offset != physical as u64 * u64::from(rl);
                        // a bad entry keeps its logical position, so the entries after it do not move
                        node.live.push(LiveRecord {
                            logical: e as usize + 1,
                            physical,
                        });
                    }
                }
            }
            for (flag, kind) in [
                (range, FindingKind::EntryIndexOutOfRange),
                (dup, FindingKind::EntryIndexDuplicate),
                (off, FindingKind::EntryOffsetWrong),
            ] {
                if flag {
                    find(kind);
                }
            }
            let slots = table + used;
            let free = LIVE_ENTRY * u64::from(n - k);
            node.entry_slots_raw = slice_at(bytes, slots, free.min(len - slots))?;
        } else {
            find(FindingKind::EntryTableOutside);
        }
    }
    let size = rl as usize;
    for (index, live) in is_live.into_iter().enumerate() {
        // a record that passes the image end is not given; its bytes stay in `data`
        let Some(b) = data.get(index * size..(index + 1) * size) else {
            break;
        };
        let class = if live {
            RecordClass::Live
        } else if b.iter().all(|&x| x == 0) || b.iter().all(|&x| x == 0xFF) {
            RecordClass::Empty
        } else if k == 0 {
            RecordClass::Unlisted
        } else {
            RecordClass::Stale
        };
        node.records.push(Record {
            index,
            class,
            bytes: b,
        });
    }
    Some(node)
}
