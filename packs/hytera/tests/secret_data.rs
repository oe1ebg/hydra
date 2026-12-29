//! Tests of the hidden ranges of an image (capability secret-data). Every image is synthetic and comes from the
//! generator in `conformance/directory/`. No test opens a file outside the repository, a network or a device.

#[path = "data/common.rs"]
mod common;

use common::*;
use hydra_pack::image::read_directory;
use hydra_pack::layout::{resolve, FieldDecl, LayoutId, Status};
use hydra_pack::secret::render::{render, render_buffer, Audience, Options};
use hydra_pack::secret::{
    hidden_ranges, Class, Hidden, Place, Scope, HEADER_RANGES, SPANS, WHOLE_NODES,
};

const REVEAL: Options = Options {
    reveal_hidden: true,
    hide_unknown_content: false,
};
const DEFAULT: Options = Options {
    reveal_hidden: false,
    hide_unknown_content: false,
};

fn ranges_of(bytes: &[u8]) -> Vec<Hidden> {
    let dir = read_directory(bytes).unwrap();
    hidden_ranges(&dir, resolve(&dir).layout)
}

fn tuple(h: &Hidden) -> (String, String, String, u64, u64, String, String) {
    let (p, m, n) = match h.place {
        Place::Header => ("header".to_owned(), "-".to_owned(), "-".to_owned()),
        Place::Node { module, node } => ("node".to_owned(), module.to_string(), node.to_string()),
    };
    (
        p,
        m,
        n,
        h.position,
        h.length,
        h.class.name().to_owned(),
        h.status.name().to_owned(),
    )
}

fn range_tuples(bytes: &[u8]) -> Vec<(String, String, String, u64, u64, String, String)> {
    let mut v: Vec<_> = ranges_of(bytes).iter().map(tuple).collect();
    v.sort_by(|a, b| (a.3, a.4, &a.5, &a.0, &a.1, &a.2).cmp(&(b.3, b.4, &b.5, &b.0, &b.1, &b.2)));
    v
}

fn manifest_tuples(
    m: &[Entry],
    file: &str,
) -> Vec<(String, String, String, u64, u64, String, String)> {
    let mut v: Vec<_> = lines(m, file, "range")
        .iter()
        .map(|e| {
            (
                e["place"].clone(),
                e["module"].clone(),
                e["node"].clone(),
                e["position"].parse().unwrap(),
                e["length"].parse().unwrap(),
                e["class"].clone(),
                e["status"].clone(),
            )
        })
        .collect();
    v.sort_by(|a, b| (a.3, a.4, &a.5, &a.0, &a.1, &a.2).cmp(&(b.3, b.4, &b.5, &b.0, &b.1, &b.2)));
    v
}

fn has_node(r: &[Hidden], node: u16) -> bool {
    r.iter()
        .any(|h| matches!(h.place, Place::Node { node: n, .. } if n == node))
}

fn node_ranges(r: &[Hidden], node: u16) -> Vec<&Hidden> {
    r.iter()
        .filter(|h| matches!(h.place, Place::Node { node: n, .. } if n == node))
        .collect()
}

fn bytes_of(image: &[u8], h: &Hidden) -> Vec<u8> {
    image[h.position as usize..(h.position + h.length) as usize].to_vec()
}

fn text(doc: &serde_json::Value) -> String {
    serde_json::to_string(doc).unwrap()
}

#[test]
fn the_declared_list_has_the_expected_nodes_spans_and_header_range() {
    let mut whole: Vec<u16> = WHOLE_NODES.iter().map(|w| w.node).collect();
    whole.sort_unstable();
    let mut expect = vec![
        8, 114, 115, 135, 174, 563, 569, 576, 605, 265, 85, 101, 102, 103, 104, 105, 107, 166, 167,
        168, 169, // the request
        1, 124, // the whole nodes of the owner's decision
        161, 40, // node 161 in place of its span, and the radio id
        67, 91, 508, 521,
        523, // the owner's decision of 2026-12-27, node 508 in place of its span
    ];
    expect.sort_unstable();
    assert_eq!(whole, expect);
    let mut spans: Vec<(u16, u64, u64, bool)> = SPANS
        .iter()
        .map(|s| (s.node, s.offset, s.len, s.scope == Scope::FirstFamily))
        .collect();
    spans.sort_unstable();
    assert_eq!(
        spans,
        vec![
            (1, 0x34, 176, false),
            (1, 0x358, 32, true),
            (1, 0x3C8, 32, true),
            (84, 0x11, 3, false),
            (799, 0x10, 6, true),
        ]
    );
    // the passwords are the only password class, and only the first family has them
    for s in SPANS.iter().filter(|s| s.class == Class::Password) {
        assert_eq!(s.scope, Scope::FirstFamily);
        assert_eq!(s.node, 1);
    }
    // the only fixed image offset is the header range at 0x5C, which ends before 0xC8
    assert_eq!(HEADER_RANGES.len(), 1);
    assert_eq!((HEADER_RANGES[0].offset, HEADER_RANGES[0].len), (0x5C, 16));
    assert!(HEADER_RANGES[0].offset + HEADER_RANGES[0].len < 0xC8);
    // the model code (0x0B) and the model string (0x3C) are not private
    for h in HEADER_RANGES {
        assert!(h.offset >= 0x5C && h.offset + h.len <= 0x6C);
    }
    // the kit declares the same range as a secret region
    let r = hydra_pack::spec()
        .region("hytera_image.header_serial")
        .unwrap();
    assert!(r.secret);
    assert_eq!((r.offset, r.size), (0x5C, 16));
}

/// The class and the status of every entry, written from the tables of the request and the owner's approval.
#[test]
fn every_class_and_status_is_the_one_of_the_request() {
    use Class::{Identity, Key, Password, Private};
    use Status::{Confirmed, Unconfirmed};
    let whole: &[(&[u16], Class, Status)] = &[
        (&[8], Password, Confirmed),
        (&[114, 115], Key, Confirmed),
        (&[135, 174, 563, 569, 576, 605], Key, Unconfirmed),
        (&[265], Identity, Unconfirmed),
        (&[85], Private, Unconfirmed),
        (&[101, 102, 103], Private, Confirmed),
        (&[104, 105, 107], Private, Confirmed),
        (&[166, 167, 168, 169], Private, Unconfirmed),
        // the owner's approval
        (&[1, 40], Identity, Unconfirmed),
        (&[124, 161], Private, Unconfirmed),
        // the owner's decision of 2026-12-27
        (&[67, 91, 508, 521, 523], Private, Unconfirmed),
    ];
    let mut count = 0;
    for (nodes, class, status) in whole {
        for node in *nodes {
            let w = WHOLE_NODES.iter().find(|w| w.node == *node).unwrap();
            assert_eq!((w.class, w.status), (*class, *status), "node {node}");
            count += 1;
        }
    }
    assert_eq!(count, WHOLE_NODES.len());
    let spans = [
        (1, 0x34, Identity, Confirmed),
        (1, 0x358, Password, Confirmed),
        (1, 0x3C8, Password, Confirmed),
        (84, 0x11, Identity, Unconfirmed),
        (799, 0x10, Identity, Confirmed),
    ];
    assert_eq!(spans.len(), SPANS.len());
    for (node, offset, class, status) in spans {
        let s = SPANS
            .iter()
            .find(|s| (s.node, s.offset) == (node, offset))
            .unwrap();
        assert_eq!(
            (s.class, s.status),
            (class, status),
            "node {node} +{offset:#x}"
        );
    }
    assert_eq!(
        (HEADER_RANGES[0].class, HEADER_RANGES[0].status),
        (Identity, Confirmed)
    );
}

#[test]
fn the_spec_says_where_the_older_family_passwords_are_not_known() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("openspec/specs/secret-data/spec.md")).unwrap();
    assert!(text.contains("## Purpose"));
    assert!(text.contains("is not known"));
    assert!(text.contains("H11.1"));
    let layout =
        std::fs::read_to_string(root.join("openspec/specs/layout-resolution/spec.md")).unwrap();
    assert!(layout.contains("## Purpose"));
    assert!(layout.contains("H9.1"));
}

#[test]
fn the_ranges_of_every_image_equal_its_manifest_entry() {
    let m = manifest();
    let images = layout_images(&m);
    assert!(images.len() >= 19);
    for file in images {
        let bytes = read(&file);
        assert_eq!(range_tuples(&bytes), manifest_tuples(&m, &file), "{file}");
    }
}

#[test]
fn the_first_family_image_with_every_region_has_the_expected_ranges() {
    let bytes = read("dir_secret_all_first.sample");
    let r = ranges_of(&bytes);
    // the lock passwords of node 8 and the two default passwords of node 1
    assert_eq!(r.iter().filter(|h| h.class == Class::Password).count(), 3);
    assert!(r
        .iter()
        .any(|h| h.place == Place::Header && h.length == 16 && h.position == 0x5C));
    let dir = read_directory(&bytes).unwrap();
    for n in dir.modules[0].nodes.iter().filter(|n| n.table_id == 135) {
        let ranges = node_ranges(&r, 135);
        assert_eq!(ranges.len(), 1);
        assert_eq!(
            (ranges[0].position, ranges[0].length),
            (n.data_position, 32)
        );
    }
    // node 1: the whole node, the identity span and the two password spans
    let n1 = dir.modules[0]
        .nodes
        .iter()
        .find(|n| n.table_id == 1)
        .unwrap();
    let mut got: Vec<(u64, u64)> = node_ranges(&r, 1)
        .iter()
        .map(|h| (h.position - n1.data_position, h.length))
        .collect();
    got.sort_unstable();
    assert_eq!(got, vec![(0, 1024), (0x34, 176), (0x358, 32), (0x3C8, 32)]);
    for node in [508, 799, 84] {
        assert!(has_node(&r, node), "{node}");
    }
    // node 161 is hidden as a whole, and node 40 and node 84 hide the radio id
    assert_eq!(node_ranges(&r, 161)[0].length, 32);
    assert_eq!(node_ranges(&r, 40)[0].length, 76);
    assert_eq!(node_ranges(&r, 84)[0].length, 3);
}

#[test]
fn the_older_family_has_no_password_range_and_node_one_hides_those_bytes() {
    let bytes = read("dir_secret_all_older.sample");
    let dir = read_directory(&bytes).unwrap();
    assert_eq!(resolve(&dir).layout, Some(LayoutId::OlderFamily));
    let r = hidden_ranges(&dir, resolve(&dir).layout);
    assert!(node_ranges(&r, 1)
        .iter()
        .all(|h| h.class != Class::Password));
    // no span for node 799 (first family only), and no whole-node range for it
    assert!(!has_node(&r, 799));
    let n1 = dir.modules[0]
        .nodes
        .iter()
        .find(|n| n.table_id == 1)
        .unwrap();
    let whole = node_ranges(&r, 1)
        .into_iter()
        .find(|h| h.length == 1024)
        .unwrap();
    assert_eq!(whole.class, Class::Identity);
    // the bytes at 0x358 and 0x3C8 are inside that range, so default local output hides them
    for off in [0x358u64, 0x3C8] {
        let p = n1.data_position + off;
        assert!(whole.position <= p && p + 32 <= whole.position + whole.length);
    }
    let doc = render(&bytes, Audience::Local, &DEFAULT).unwrap();
    let at = n1.data_position + 0x358;
    assert!(flatten(&doc)
        .iter()
        .any(|p| p.0 <= at && at + 32 <= p.0 + p.1 && p.2 == Shown::Marker));
    let doc = render(&bytes, Audience::Local, &REVEAL).unwrap();
    let want = bytes[at as usize..at as usize + 32].to_vec();
    assert!(text(&doc).contains(&hex(&want)));
}

#[test]
fn absent_nodes_give_no_range_and_short_nodes_hide_the_part_that_exists() {
    let bytes = read("dir_secret_absent.sample");
    let dir = read_directory(&bytes).unwrap();
    assert!(dir.findings.is_empty());
    let r = hidden_ranges(&dir, resolve(&dir).layout);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].place, Place::Header);
    let doc = render(&bytes, Audience::Local, &DEFAULT).unwrap();
    assert!(doc["findings"].as_array().unwrap().is_empty());

    let bytes = read("dir_secret_short.sample");
    let dir = read_directory(&bytes).unwrap();
    assert!(dir.findings.is_empty());
    let r = hidden_ranges(&dir, resolve(&dir).layout);
    // the nodes end inside their span: the part of the span that exists is hidden
    let part = |node: u16| -> Vec<(u64, u64)> {
        let n = dir.modules[0]
            .nodes
            .iter()
            .find(|n| n.table_id == node)
            .unwrap();
        node_ranges(&r, node)
            .iter()
            .map(|h| (h.position - n.data_position, h.length))
            .collect()
    };
    assert_eq!(part(508), [(0, 0x30)]);
    assert_eq!(part(799), [(0x10, 3)]);
    assert_eq!(part(84), [(0x11, 2)]);
    // node 1 has 0x100 bytes: it ends before its password spans, and they give no range
    assert_eq!(part(1), [(0, 0x100), (0x34, 176)]);
    let doc = render(&bytes, Audience::Local, &DEFAULT).unwrap();
    assert!(shows_no_hidden_byte(&doc, &r));
    assert!(doc["findings"].as_array().unwrap().is_empty());
}

#[test]
fn a_layout_that_is_not_known_hides_the_nodes_with_spans_as_whole_nodes() {
    let bytes = read("dir_secret_unknown.sample");
    let dir = read_directory(&bytes).unwrap();
    let res = resolve(&dir);
    assert_eq!(res.layout, None);
    let r = hidden_ranges(&dir, None);
    for n in dir.modules[0].nodes.iter().filter(|n| n.table_id != 38) {
        let ranges = node_ranges(&r, n.table_id);
        assert_eq!(ranges.len(), 1, "{}", n.table_id);
        assert_eq!(
            (ranges[0].position, ranges[0].length),
            (n.data_position, u64::from(n.data_len)),
            "{}",
            n.table_id
        );
    }
    for node in [1, 161, 508, 799, 84, 40] {
        assert!(has_node(&r, node), "{node}");
    }
    assert!(!has_node(&r, 38));
}

/// No byte at a position in `ranges` is shown with its content.
fn shows_no_hidden_byte(doc: &serde_json::Value, ranges: &[Hidden]) -> bool {
    flatten(doc)
        .iter()
        .filter(|p| matches!(p.2, Shown::Content(_)))
        .all(|p| {
            ranges
                .iter()
                .all(|h| p.0 + p.1 <= h.position || h.position + h.length <= p.0)
        })
}

#[test]
fn a_node_is_hidden_as_a_whole_when_one_of_its_two_ids_is_listed() {
    let bytes = read("dir_secret_id_mismatch.sample");
    let dir = read_directory(&bytes).unwrap();
    assert!(dir.findings.is_empty());
    assert_eq!(resolve(&dir).layout, Some(LayoutId::FirstFamily));
    let r = ranges_of(&bytes);
    for audience in [Audience::Local, Audience::Shared] {
        let doc = render(&bytes, audience, &DEFAULT).unwrap();
        let mut hidden = Vec::new();
        for n in dir.modules[0]
            .nodes
            .iter()
            .filter(|n| n.table_id != n.header_id)
        {
            let whole = node_ranges(&r, n.table_id)
                .iter()
                .any(|h| (h.position, h.length) == (n.data_position, u64::from(n.data_len)));
            // node 705 has two ids that differ, and none of them is listed
            assert_eq!(whole, n.table_id != 705, "{}", n.table_id);
            if whole {
                hidden.push(n.table_id);
            }
        }
        assert_eq!(hidden, [700, 161, 702, 508]);
        assert!(shows_no_hidden_byte(&doc, &r));
        // a finding names the place and nothing else
        let want: Vec<_> = hidden
            .iter()
            .map(|n| serde_json::json!({"kind": "node_id_mismatch", "module": 1, "node": n}))
            .collect();
        assert_eq!(doc["findings"].as_array().unwrap(), &want);
    }
}

#[test]
fn the_nodes_that_can_hold_copies_are_hidden_as_a_whole_in_every_layout() {
    for file in ["dir_secret_all_first.sample", "dir_secret_all_older.sample"] {
        let bytes = read(file);
        let dir = read_directory(&bytes).unwrap();
        let known = resolve(&dir).layout;
        assert!(known.is_some());
        for node in [67, 91, 508, 521, 523] {
            let n = dir.modules[0]
                .nodes
                .iter()
                .find(|n| n.table_id == node)
                .unwrap();
            let whole = (n.data_position, u64::from(n.data_len));
            for layout in [
                known,
                Some(LayoutId::OlderVariantA),
                Some(LayoutId::OlderVariantB),
                None,
            ] {
                let r = hidden_ranges(&dir, layout);
                let got: Vec<_> = node_ranges(&r, node)
                    .iter()
                    .map(|h| (h.position, h.length))
                    .collect();
                assert_eq!(got, [whole], "{file}: node {node}, {layout:?}");
            }
            // hidden by default, shown locally with the option, never in shared output
            let shown = |audience, o: &Options| {
                flatten(&render(&bytes, audience, o).unwrap())
                    .into_iter()
                    .filter(|p| whole.0 <= p.0 && p.0 < whole.0 + whole.1)
                    .all(|p| matches!(p.2, Shown::Content(_)))
            };
            assert!(!shown(Audience::Local, &DEFAULT), "{file}: node {node}");
            assert!(shown(Audience::Local, &REVEAL), "{file}: node {node}");
            assert!(!shown(Audience::Shared, &REVEAL), "{file}: node {node}");
        }
    }
}

#[test]
fn a_flipped_bit_in_one_id_of_a_listed_node_shows_no_hidden_byte() {
    for file in [
        "dir_secret_all_first.sample",
        "dir_secret_all_older.sample",
        "dir_secret_variant_a.sample",
        "dir_secret_variant_b.sample",
    ] {
        let bytes = read(file);
        let dir = read_directory(&bytes).unwrap();
        let ranges = ranges_of(&bytes);
        let m = &dir.modules[0];
        let table = m.position + 20 + u64::from(m.node_data_len);
        for (j, n) in m.nodes.iter().enumerate() {
            let entry = table + 6 * j as u64;
            for (at, bits) in [(entry, 16), (n.position, 11)] {
                for bit in 0..bits {
                    let mut b = bytes.clone();
                    b[at as usize + bit / 8] ^= 1 << (bit % 8);
                    for audience in [Audience::Local, Audience::Shared] {
                        let doc = render(&b, audience, &DEFAULT).unwrap();
                        assert!(
                            shows_no_hidden_byte(&doc, &ranges),
                            "{file}: node {}, bit {bit} at {at}",
                            n.table_id
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn shared_output_does_not_change_with_the_content_of_the_nodes() {
    for file in ["dir_secret_all_first.sample", "dir_secret_all_older.sample"] {
        let bytes = read(file);
        let dir = read_directory(&bytes).unwrap();
        let shared = render(&bytes, Audience::Shared, &DEFAULT).unwrap();
        for n in dir.modules.iter().flat_map(|m| &m.nodes) {
            let s = n.data_position as usize;
            for blank in [0x00, 0xFF] {
                let mut b = bytes.clone();
                b[s..s + n.data.len()].fill(blank);
                assert_eq!(
                    render(&b, Audience::Shared, &DEFAULT).unwrap(),
                    shared,
                    "{file}: node {}",
                    n.table_id
                );
            }
        }
    }
}

/// An image with 2,047 node table entries that all point at one node with the record count `n` and 20,000 bytes.
fn crafted(n: u32) -> Vec<u8> {
    const DATA: u32 = 20_000;
    const COUNT: u32 = 2047;
    let mut b = vec![0u8; 0xC8];
    b[0] = 1 << 1;
    b[1] = 1;
    b[2..6].copy_from_slice(b"RCDB");
    let node_data = 22 + DATA;
    // module header: id 1, node count, node data length, node table position
    b.extend(((1 << 5) | (COUNT << 16)).to_le_bytes());
    b.extend([0; 8]);
    b.extend(node_data.to_le_bytes());
    b.extend((20 + node_data).to_le_bytes());
    // node header
    b.extend((900 | (n << 16)).to_le_bytes());
    b.extend([0; 10]);
    b.extend(DATA.to_le_bytes());
    b.extend(22u32.to_le_bytes());
    b.extend((0..DATA).map(|i| (i % 251) as u8 + 1));
    for _ in 0..COUNT {
        b.extend(900u16.to_le_bytes());
        b.extend(0u32.to_le_bytes());
    }
    let table = b.len() as u32;
    b.push(1);
    b.extend(0u32.to_le_bytes());
    b[0xC4..0xC8].copy_from_slice(&table.to_le_bytes());
    b
}

#[test]
fn the_output_of_nodes_without_records_is_bounded_and_says_what_it_leaves_out() {
    // N = 0, a length that does not divide by N, and nodes past the record limit of the reader
    for n in [0, 3, 1] {
        let bytes = crafted(n);
        for audience in [Audience::Local, Audience::Shared] {
            let doc = render(&bytes, audience, &DEFAULT).unwrap();
            let size = text(&doc).len();
            println!("N = {n}, {}: {size} bytes of output", audience.name());
            assert!(size < 2_000_000, "N = {n}: {size}");
            let nodes = doc["modules"][0]["nodes"].as_array().unwrap();
            assert_eq!(nodes.len(), 2047);
            let left_out = doc["findings"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|f| f["kind"] == "output_limit")
                .count();
            assert!(left_out > 1900 && left_out < 2047, "N = {n}: {left_out}");
            // a node that is left out keeps the place and the length of its bytes
            let place = serde_json::json!([{"name": "node-900", "offset": 0, "length": 20_000}]);
            let places = nodes
                .iter()
                .filter(|x| x["rest"]["unknown"] == place)
                .count();
            if audience == Audience::Local {
                assert_eq!(places, left_out);
            } else {
                assert!(places >= left_out);
            }
        }
    }
    // no image of the conformance set with a consistent directory reaches the limit
    for file in secret_images() {
        let doc = render(&read(&file), Audience::Local, &DEFAULT).unwrap();
        assert!(!text(&doc["findings"]).contains("output_limit"), "{file}");
    }
}

#[test]
fn debug_output_holds_no_record_bytes() {
    let flat = |s: String| -> String { s.chars().filter(|c| !c.is_whitespace()).collect() };
    let bytes = read("dir_secret_all_first.sample");
    let dir = read_directory(&bytes).unwrap();
    // the file reader wants the two variant bytes of a real image
    let mut variant = bytes.clone();
    variant[..2].copy_from_slice(&[0x16, 0x01]);
    let file = hydra_pack::file::parse(&variant).unwrap();
    let mut shown = vec![
        format!("{dir:?}"),
        flat(format!("{dir:#?}")),
        format!("{file:?}"),
        flat(format!("{file:#?}")),
    ];
    let field = [FieldDecl {
        name: "f",
        offset: 0,
        len: 16,
        mask: 0,
    }];
    for r in dir.modules[0].nodes.iter().flat_map(|n| &n.records) {
        let d = hydra_pack::layout::decode_record(&field, r.bytes);
        shown.push(format!("{r:?} {d:?}"));
        shown.push(flat(format!("{r:#?} {d:#?}")));
    }
    let shown: Vec<String> = shown.into_iter().map(flat).collect();
    for n in &dir.modules[0].nodes {
        for c in n.data.as_chunks::<4>().0 {
            let list = flat(format!("{c:?}"));
            let list = list.trim_matches(['[', ']']);
            for s in &shown {
                assert!(!s.contains(list), "node {}", n.table_id);
            }
        }
    }
    // the lengths are there
    assert!(shown[0].contains("data:1024bytes"));
}

#[test]
fn a_node_with_cut_data_gives_a_range_inside_the_image() {
    let bytes = read("dir_fault_secret_cut.sample");
    let dir = read_directory(&bytes).unwrap();
    assert!(!dir.findings.is_empty());
    let r = hidden_ranges(&dir, resolve(&dir).layout);
    let cut = node_ranges(&r, 135);
    assert_eq!(cut.len(), 1);
    assert!(cut[0].position + cut[0].length <= bytes.len() as u64);
    assert_eq!(cut[0].position + cut[0].length, bytes.len() as u64);
    for audience in [Audience::Local, Audience::Shared] {
        for o in [DEFAULT, REVEAL] {
            render(&bytes, audience, &o).unwrap();
        }
    }
}

/// The images whose ranges are checked for leaks.
fn secret_images() -> Vec<String> {
    layout_images(&manifest())
}

#[test]
fn default_local_output_shows_the_marker_and_no_range_byte() {
    let mut checked = 0;
    for file in secret_images() {
        let bytes = read(&file);
        let doc = render(&bytes, Audience::Local, &DEFAULT).unwrap();
        let out = text(&doc);
        assert!(doc.get("hidden_values_included").is_none(), "{file}");
        let ranges = ranges_of(&bytes);
        for h in &ranges {
            let b = bytes_of(&bytes, h);
            // a range is split into records in the output, so each chunk of 8 bytes is searched. A chunk occurs
            // once in the image, so a find in the output is a leak. (The range of the cut node covers tables of
            // the image: its chunks repeat, and the check by position below covers it.)
            if file == "dir_fault_secret_cut.sample" {
                continue;
            }
            for c in chunks8(&b) {
                assert_eq!(bytes.windows(8).filter(|w| *w == c).count(), 1, "{file}");
                for form in encodings(c) {
                    assert!(!out.contains(&form), "{file}: {:?}", tuple(h));
                    checked += 1;
                }
            }
        }
        // where a range was, the marker is
        let pieces = flatten(&doc);
        for h in &ranges {
            for p in h.position..h.position + h.length {
                let hit = pieces.iter().find(|q| q.0 <= p && p < q.0 + q.1);
                assert_eq!(hit.map(|q| &q.2), Some(&Shown::Marker), "{file} at {p}");
            }
        }
        if !ranges.is_empty() {
            assert!(out.contains("{\"redacted\":true}"), "{file}");
        }
    }
    assert!(checked > 100);
}

#[test]
fn reveal_hidden_shows_the_ranges_and_says_so() {
    let bytes = read("dir_secret_all_first.sample");
    let doc = render(&bytes, Audience::Local, &REVEAL).unwrap();
    assert_eq!(doc["hidden_values_included"], true);
    let pieces = flatten(&doc);
    for h in ranges_of(&bytes) {
        for p in h.position..h.position + h.length {
            let hit = pieces.iter().find(|q| q.0 <= p && p < q.0 + q.1);
            let Some((start, _, Shown::Content(c))) = hit else {
                panic!("{:?} at {p} is not shown", tuple(&h));
            };
            assert_eq!(c[(p - start) as usize], bytes[p as usize]);
        }
    }
    let default = render(&bytes, Audience::Local, &DEFAULT).unwrap();
    assert!(default.get("hidden_values_included").is_none());
    assert!(!text(&default).contains("hidden values are included"));
}

#[test]
fn shared_output_never_holds_a_range_and_never_says_hidden_values_are_included() {
    for file in secret_images() {
        let bytes = read(&file);
        for o in [DEFAULT, REVEAL] {
            let doc = render(&bytes, Audience::Shared, &o).unwrap();
            assert!(doc.get("hidden_values_included").is_none(), "{file}");
            let out = text(&doc);
            for h in ranges_of(&bytes) {
                let b = bytes_of(&bytes, &h);
                for c in chunks8(&b) {
                    for form in encodings(c) {
                        assert!(!out.contains(&form), "{file}: {:?}", tuple(&h));
                    }
                }
            }
            // no content of a region with no declared meaning: place and length only
            for p in flatten(&doc) {
                assert!(
                    matches!(p.2, Shown::Marker | Shown::PlaceOnly) || is_declared(&p),
                    "{file}"
                );
            }
        }
    }
}

/// A piece with content in shared output must be a declared header value.
fn is_declared(p: &Piece) -> bool {
    let declared = [(0u64, 6u64), (0x0B, 16), (0x3C, 28), (0x6C, 12), (0xC4, 4)];
    declared.contains(&(p.0, p.1))
}

#[test]
fn a_pattern_in_regions_with_no_declared_meaning_does_not_leave_shared_output() {
    let m = manifest();
    let file = "dir_secret_planted.sample";
    let plant = lines(&m, file, "planted")[0];
    let pattern: Vec<u8> = (0..plant["pattern"].len() / 2)
        .map(|i| u8::from_str_radix(&plant["pattern"][2 * i..2 * i + 2], 16).unwrap())
        .collect();
    let places: Vec<u64> = plant["positions"]
        .split(',')
        .map(|x| x.parse().unwrap())
        .collect();
    assert_eq!(places.len(), 3);
    let bytes = read(file);
    for p in &places {
        assert_eq!(
            &bytes[*p as usize..*p as usize + pattern.len()],
            &pattern[..]
        );
    }
    for o in [DEFAULT, REVEAL] {
        let doc = render(&bytes, Audience::Shared, &o).unwrap();
        let out = text(&doc);
        for form in encodings(&pattern) {
            assert!(!out.contains(&form));
        }
        // each region is listed by its place and length
        let pieces = flatten(&doc);
        for p in &places {
            let q = pieces
                .iter()
                .find(|q| q.0 <= *p && *p + pattern.len() as u64 <= q.0 + q.1)
                .expect("the region is listed");
            assert_eq!(q.2, Shown::PlaceOnly);
        }
    }
    // local output shows it: it is not a listed range
    let local = text(&render(&bytes, Audience::Local, &DEFAULT).unwrap());
    assert!(local.contains(&hex(&pattern)));
}

#[test]
fn local_output_shows_unknown_bytes_outside_the_ranges_and_loses_no_byte() {
    for file in secret_images() {
        let bytes = read(&file);
        let doc = render(&bytes, Audience::Local, &DEFAULT).unwrap();
        let pieces = flatten(&doc);
        // no byte is covered twice
        let mut seen = vec![0u8; bytes.len()];
        for (pos, len, shown) in &pieces {
            for i in *pos..*pos + *len {
                seen[i as usize] += 1;
            }
            if let Shown::Content(c) = shown {
                assert_eq!(
                    &bytes[*pos as usize..(*pos + *len) as usize],
                    &c[..],
                    "{file}"
                );
            }
        }
        // in the cut image the data of node 135 runs over the data of the nodes after it
        if file != "dir_fault_secret_cut.sample" {
            assert!(seen.iter().all(|&c| c <= 1), "{file}");
        }
        // the header and all node data are covered
        assert!(seen[..0xC8].iter().all(|&c| c == 1), "{file}");
        let dir = read_directory(&bytes).unwrap();
        for n in dir.modules.iter().flat_map(|m| &m.nodes) {
            let s = n.data_position as usize;
            let once = file != "dir_fault_secret_cut.sample";
            assert!(
                seen[s..s + n.data.len()]
                    .iter()
                    .all(|&c| if once { c == 1 } else { c >= 1 }),
                "{file}"
            );
        }
        // the unknown bytes outside every range are shown with their content
        let ranges = ranges_of(&bytes);
        let outside = |p: u64| {
            !ranges
                .iter()
                .any(|h| h.position <= p && p < h.position + h.length)
        };
        // the bytes with no known meaning in the records of the tables are hidden too (capability codeplug-tables)
        let undecoded = hydra_pack::tables::undecoded_ranges_all(&dir, resolve(&dir).layout);
        let in_undecoded = |p: u64| undecoded.iter().any(|&(a, b)| a <= p && p < b);
        // a byte with some unknown bits, and the digit bytes of a phone number, show the marker
        let mut partial = std::collections::BTreeSet::new();
        for n in dir.modules.iter().flat_map(|m| &m.nodes) {
            let fields = hydra_pack::layout::declared_fields(resolve(&dir).layout, n.table_id);
            for r in &n.records {
                let base = n.data_position + (r.index * r.bytes.len()) as u64;
                for u in hydra_pack::layout::decode_record(fields, r.bytes).unknown_bits {
                    partial.insert(base + u.offset as u64);
                }
                // the digit bytes behind the length of a phone number
                if n.table_id == 704 && fields.len() > 1 && r.bytes.len() >= 0x40 {
                    let used = hydra_pack::layout::phone_used(r.bytes[0x2F]);
                    partial.extend((0x30 + used..0x40).map(|o| base + o as u64));
                }
            }
        }
        for (pos, len, shown) in &pieces {
            if (*pos..*pos + *len).all(in_undecoded) && matches!(shown, Shown::Marker) {
                continue;
            }
            if (*pos..*pos + *len).all(|p| partial.contains(&p)) && matches!(shown, Shown::Marker) {
                continue;
            }
            if (*pos..*pos + *len).all(outside) && !matches!(shown, Shown::Content(_)) {
                panic!("{file}: a piece outside every range at {pos} has no content");
            }
        }
    }
}

#[test]
fn the_image_is_never_changed() {
    for file in secret_images() {
        let bytes = read(&file);
        let before = bytes.clone();
        let dir = read_directory(&bytes).unwrap();
        let _ = resolve(&dir);
        let _ = hidden_ranges(&dir, resolve(&dir).layout);
        for audience in [Audience::Local, Audience::Shared] {
            for o in [DEFAULT, REVEAL] {
                render(&bytes, audience, &o).unwrap();
            }
        }
        assert_eq!(bytes, before, "{file}");
    }
}

#[test]
fn a_field_or_unknown_entry_that_overlaps_a_range_shows_the_marker_with_place_and_length() {
    let buf: Vec<u8> = (0..40u32).map(|i| (i * 13 + 5) as u8).collect();
    let hidden = [Hidden {
        position: 1000 + 10,
        length: 8,
        class: Class::Key,
        place: Place::Header,
        status: Status::Unconfirmed,
    }];
    let fields = [
        FieldDecl {
            name: "before",
            offset: 0,
            len: 4,
            mask: 0,
        },
        FieldDecl {
            name: "across",
            offset: 8,
            len: 6,
            mask: 0,
        },
        FieldDecl {
            name: "cut",
            offset: 38,
            len: 6,
            mask: 0,
        },
    ];
    let doc = render_buffer(
        "rec",
        &fields,
        &buf,
        1000,
        &hidden,
        Audience::Local,
        &DEFAULT,
    );
    let f = doc["fields"].as_array().unwrap();
    assert_eq!(f[0]["hex"], hex(&buf[0..4]));
    assert!(rigpack_codec::secrets::is_marker(&f[1]["hex"]));
    assert_eq!(
        (f[1]["offset"].as_u64(), f[1]["length"].as_u64()),
        (Some(8), Some(6))
    );
    assert_eq!(f[2]["absent"], true);
    // the unknown bytes keep place and length, and the hidden part is the marker
    let u = doc["unknown"].as_array().unwrap();
    let total: u64 = u.iter().map(|e| e["length"].as_u64().unwrap()).sum();
    // bytes 0..4 and 8..14 are fields; 4..8, 14..38 and 38..40 are unknown
    assert_eq!(total, 4 + 24 + 2);
    let marked: Vec<(u64, u64)> = u
        .iter()
        .filter(|e| rigpack_codec::secrets::is_marker(&e["unknown_hex"]))
        .map(|e| (e["offset"].as_u64().unwrap(), e["length"].as_u64().unwrap()))
        .collect();
    assert_eq!(marked, vec![(14, 4)]);
    let out = text(&doc);
    assert!(!out.contains(&hex(&buf[14..18])));
    // with the option, the bytes of the overlap are shown (local), and not in shared output
    let shown = text(&render_buffer(
        "rec",
        &fields,
        &buf,
        1000,
        &hidden,
        Audience::Local,
        &REVEAL,
    ));
    assert!(shown.contains(&hex(&buf[8..14])));
    let shared = render_buffer(
        "rec",
        &fields,
        &buf,
        1000,
        &hidden,
        Audience::Shared,
        &REVEAL,
    );
    assert!(!text(&shared).contains(&hex(&buf[14..18])));
    assert!(rigpack_codec::secrets::is_marker(
        &shared["fields"][1]["hex"]
    ));
}

#[test]
fn no_error_or_finding_holds_a_range_byte() {
    let m = manifest();
    for file in secret_images() {
        let bytes = read(&file);
        let ranges = ranges_of(&bytes);
        let dir = read_directory(&bytes).unwrap();
        let mut shown = String::new();
        for f in &dir.findings {
            shown += &format!("{f:?} {}", f.kind.name());
        }
        for f in resolve(&dir).findings {
            shown += &format!("{f} {f:?}");
        }
        for h in &ranges {
            shown += &format!("{h:?}");
        }
        let doc = render(&bytes, Audience::Local, &REVEAL).unwrap();
        shown += &text(&doc["findings"]);
        shown += &text(&doc["hidden_ranges"]);
        for h in &ranges {
            let b = bytes_of(&bytes, h);
            for c in chunks8(&b) {
                for form in encodings(c) {
                    assert!(!shown.contains(&form), "{file}");
                }
            }
        }
        let _ = &m;
    }
    // refusals name a reason and hold no bytes
    for file in [
        "dir_narrow.sample",
        "dir_no_magic.sample",
        "dir_too_short.sample",
    ] {
        let bytes = read(file);
        let err = render(&bytes, Audience::Local, &REVEAL).unwrap_err();
        assert!(!format!("{err:?}").is_empty());
    }
}

#[test]
fn damaged_images_give_a_result_or_a_refusal_and_never_panic() {
    for file in secret_images() {
        let bytes = read(&file);
        for cut in (0..bytes.len()).step_by(97) {
            let _ = render(&bytes[..cut], Audience::Local, &DEFAULT);
        }
        for i in (0..bytes.len()).step_by(41) {
            for v in [0x01u8, 0xFF, 0x80] {
                let mut b = bytes.clone();
                b[i] ^= v;
                for audience in [Audience::Local, Audience::Shared] {
                    let _ = render(&b, audience, &REVEAL);
                }
                if let Ok(d) = read_directory(&b) {
                    let _ = hidden_ranges(&d, resolve(&d).layout);
                }
            }
        }
    }
}

#[test]
fn the_new_modules_do_no_io() {
    for sub in ["src/layout", "src/secret"] {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(sub);
        for entry in std::fs::read_dir(dir).unwrap() {
            let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
            for banned in [
                "std::fs",
                "std::net",
                "std::process",
                "std::io",
                "nusb",
                "rigpack_io",
            ] {
                assert!(!text.contains(banned), "{sub}: {banned}");
            }
        }
    }
}

#[test]
fn the_generator_makes_the_images_of_the_spec() {
    let m = manifest();
    let names: Vec<String> = m
        .iter()
        .filter(|e| e["type"] == "image")
        .map(|e| e["file"].clone())
        .collect();
    for want in [
        "dir_layout_first.sample",
        "dir_layout_older.sample",
        "dir_layout_variant_a.sample",
        "dir_layout_variant_b.sample",
        "dir_secret_all_first.sample",
        "dir_secret_all_older.sample",
        "dir_secret_absent.sample",
        "dir_secret_short.sample",
        "dir_secret_unknown.sample",
        "dir_secret_planted.sample",
        "dir_secret_id_mismatch.sample",
        "dir_secret_variant_a.sample",
        "dir_secret_variant_b.sample",
        "dir_fault_secret_cut.sample",
    ] {
        assert!(names.iter().any(|n| n == want), "{want}");
    }
}

const PLACE_ONLY: Options = Options {
    reveal_hidden: false,
    hide_unknown_content: true,
};

/// The positions of an image that a list of pieces covers, with what each shows.
fn covered(pieces: &[Piece]) -> std::collections::BTreeMap<u64, bool> {
    let mut m = std::collections::BTreeMap::new();
    for (offset, len, shown) in pieces {
        for p in *offset..offset + len {
            m.insert(p, *shown == Shown::Marker);
        }
    }
    m
}

#[test]
fn the_option_that_hides_unknown_content_shows_place_and_length_only_and_keeps_the_marker() {
    let mut checked = 0;
    for file in secret_images() {
        let bytes = read(&file);
        for audience in [Audience::Local, Audience::Shared] {
            let default = render(&bytes, audience, &DEFAULT).unwrap();
            let hidden = render(&bytes, audience, &PLACE_ONLY).unwrap();
            let before = flatten(&default);
            let after = flatten(&hidden);
            // no unknown entry holds content or a zero flag, outside the marker
            for p in &after {
                assert!(
                    matches!(p.2, Shown::Marker | Shown::PlaceOnly)
                        || before.iter().any(|q| q.2 != Shown::PlaceOnly && q.0 == p.0),
                    "{file}: {p:?}"
                );
                if let Shown::Content(c) = &p.2 {
                    // a declared field of the header (not the three header texts) or of a record keeps its hex
                    assert_eq!(c.len() as u64, p.1, "{file}");
                }
            }
            // the place and the length of every byte stay covered once, and the markers stay where they were
            let (a, b) = (covered(&before), covered(&after));
            assert_eq!(
                before.iter().map(|p| p.1).sum::<u64>(),
                after.iter().map(|p| p.1).sum::<u64>(),
                "{file}"
            );
            assert_eq!(a, b, "{file}");
            checked += 1;
        }
        // the document of the default options does not change with the new field off
        assert_eq!(
            render(&bytes, Audience::Local, &DEFAULT).unwrap(),
            render(
                &bytes,
                Audience::Local,
                &Options {
                    reveal_hidden: false,
                    hide_unknown_content: false
                }
            )
            .unwrap()
        );
    }
    assert!(checked > 40);
}

/// An image with text, a zero byte and planted bytes in the three header text values.
fn header_text_image() -> Vec<u8> {
    let mut bytes = read(&secret_images()[0]);
    let mut put = |at: usize, len: usize, v: &[u8]| {
        let mut b = v.to_vec();
        b.resize(len, 0);
        bytes[at..at + len].copy_from_slice(&b);
    };
    put(
        0x0B,
        16,
        b"AB\0\0\xc1\x5a\x7e\x90\xb3\xd2\xf4\xa6\xe8\x09\x1b\x2c",
    );
    put(0x3C, 28, b"Model X\0\xc3\xa4planted-tail");
    // a part before the first zero byte that is not ASCII
    put(0x6C, 12, b"1.\xff2\0\xaa\xbb\xcc");
    bytes
}

#[test]
fn the_three_header_texts_show_text_up_to_the_first_zero_byte_and_the_rest_by_count_with_the_option_on(
) {
    let bytes = header_text_image();
    for audience in [Audience::Local, Audience::Shared] {
        let doc = render(&bytes, audience, &PLACE_ONLY).unwrap();
        let fields = doc["header"]["fields"].as_array().unwrap();
        let get = |name: &str| fields.iter().find(|f| f["name"] == name).unwrap();
        for (name, offset, length, text, rest) in [
            ("model_code", 0x0B, 16, serde_json::json!("AB"), 13),
            ("model_string", 0x3C, 28, serde_json::json!("Model X"), 20),
            ("firmware_version", 0x6C, 12, serde_json::Value::Null, 7),
        ] {
            let f = get(name);
            assert_eq!(f["offset"], offset, "{name}");
            assert_eq!(f["length"], length, "{name}");
            assert_eq!(f["text"], text, "{name}");
            assert_eq!(f["rest_length"], rest, "{name}");
            assert!(f.get("hex").is_none(), "{name}");
        }
        let all = doc.to_string();
        for planted in [
            &[0xc1u8, 0x5a, 0x7e, 0x90, 0xb3, 0xd2, 0xf4, 0xa6][..],
            b"planted-tail",
            &[0xaa, 0xbb, 0xcc],
        ] {
            for f in encodings(planted) {
                assert!(!all.contains(&f), "{audience:?}: {f}");
            }
        }
        // the other header fields keep their hex
        assert!(get("directory_start").get("hex").is_some());
    }
    // with the option off the document keeps the hex of the three fields
    let doc = render(&bytes, Audience::Local, &DEFAULT).unwrap();
    let f = &doc["header"]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "model_code")
        .unwrap()
        .clone();
    assert!(f.get("hex").is_some() && f.get("text").is_none());
}

#[test]
fn a_header_text_that_overlaps_a_hidden_range_keeps_the_marker_with_the_option_on() {
    for file in secret_images() {
        let bytes = read(&file);
        let doc = render(&bytes, Audience::Local, &PLACE_ONLY).unwrap();
        let hidden: Vec<_> = ranges_of(&bytes);
        for f in doc["header"]["fields"].as_array().unwrap() {
            let (o, l) = (f["offset"].as_u64().unwrap(), f["length"].as_u64().unwrap());
            let overlaps = hidden.iter().any(|h| {
                matches!(h.place, Place::Header) && h.position < o + l && o < h.position + h.length
            });
            if overlaps && f.get("absent").is_none() {
                assert!(
                    rigpack_codec::secrets::is_marker(&f["hex"]) && f.get("text").is_none(),
                    "{file}: {f}"
                );
            }
        }
    }
}

#[test]
fn the_render_options_are_off_by_default() {
    let d = Options::default();
    assert!(!d.hide_unknown_content && !d.reveal_hidden);
    let mut shown = 0;
    for file in secret_images() {
        let bytes = read(&file);
        let off = Options {
            reveal_hidden: false,
            hide_unknown_content: false,
        };
        let doc = render(&bytes, Audience::Local, &Options::default()).unwrap();
        assert_eq!(
            doc,
            render(&bytes, Audience::Local, &off).unwrap(),
            "{file}"
        );
        // local output with the default options shows the content of unknown bytes outside the hidden ranges
        shown += flatten(&doc)
            .iter()
            .filter(|p| matches!(p.2, Shown::Content(_)))
            .count();
    }
    assert!(shown > 0);
}
