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
};
const DEFAULT: Options = Options {
    reveal_hidden: false,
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
            (508, 0x28, 32, false),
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
    // a status for every entry
    assert!(WHOLE_NODES.iter().any(|w| w.status == Status::Unconfirmed));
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
    assert_eq!(r.iter().filter(|h| h.class == Class::Password).count(), 2);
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
    assert!(r.iter().all(|h| h.class != Class::Password));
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
fn absent_nodes_and_short_nodes_give_no_range_and_no_finding() {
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
    // node 508 (0x30 bytes), node 799 (12) and node 84 (0x10) are shorter than offset + length: no span applies
    for node in [508, 799, 84] {
        assert!(!has_node(&r, node), "{node}");
    }
    assert!(has_node(&r, 1));
    let doc = render(&bytes, Audience::Local, &DEFAULT).unwrap();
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
        for (pos, len, shown) in &pieces {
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
        },
        FieldDecl {
            name: "across",
            offset: 8,
            len: 6,
        },
        FieldDecl {
            name: "cut",
            offset: 38,
            len: 6,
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
        "dir_fault_secret_cut.sample",
    ] {
        assert!(names.iter().any(|n| n == want), "{want}");
    }
}
