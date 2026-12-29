//! Tests of the tables of an image (capability codeplug-tables). Every image is synthetic and comes from the
//! generator in `conformance/directory/`. No test opens a file outside the repository, a network or a device.

#[path = "data/common.rs"]
mod common;

use common::*;
use hydra_pack::image::{read_directory, Directory, Node};
use hydra_pack::layout::{
    declared_fields, decode_record, field_specs, first_family_fields, record_key, resolve, Holds,
    LayoutId, Status, MEMBER_ENTRIES, NODE_35, SOURCE,
};
use hydra_pack::layout::{FieldSpec, ValueType};
use hydra_pack::secret::render::{render, render_buffer, Audience, Options};
use hydra_pack::tables::{self, Hide};
use serde_json::{json, Value};

const REVEAL: Options = Options {
    reveal_hidden: true,
    hide_unknown_content: false,
};
const DEFAULT: Options = Options {
    reveal_hidden: false,
    hide_unknown_content: false,
};

const TABLE_IMAGES: [&str; 7] = [
    "dir_fields_basic.sample",
    "dir_fields_unlisted.sample",
    "dir_tables_basic.sample",
    "dir_tables_edges.sample",
    "dir_tables_gap.sample",
    "dir_tables_values.sample",
    "dir_tables_hidden.sample",
];

fn local(file: &str, o: &Options) -> Value {
    render(&read(file), Audience::Local, o).unwrap()
}

fn tables_of(file: &str) -> Value {
    local(file, &DEFAULT)["tables"].clone()
}

fn from_hex(h: &str) -> Vec<u8> {
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn first_family_images(m: &[Entry]) -> Vec<String> {
    m.iter()
        .filter(|e| e["type"] == "layout" && e["layout"] == "first_family")
        .map(|e| e["file"].clone())
        .collect()
}

fn node_of<'d, 'a>(d: &'d Directory<'a>, id: u16) -> &'d Node<'a> {
    let mut nodes = d.modules.iter().flat_map(|m| &m.nodes);
    nodes.find(|n| n.table_id == id).unwrap()
}

fn field<'a>(entry: &'a Value, name: &str) -> &'a Value {
    entry["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == name)
        .unwrap()
}

fn zone<'a>(t: &'a Value, name: &str) -> &'a Value {
    t["zones"]
        .as_array()
        .unwrap()
        .iter()
        .find(|z| field(z, "name")["value"] == name)
        .unwrap_or_else(|| panic!("{name}"))
}

#[test]
fn the_dictionary_declares_each_field_once_and_equals_the_code_table() {
    let spec = hydra_pack::spec();
    let fields = first_family_fields();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("spec/fields.json");
    let raw: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let raw_fields = raw["fields"].as_array().unwrap();
    for f in &fields {
        let key = f.key();
        let matching: Vec<_> = spec.fields.iter().filter(|d| d.key == key).collect();
        assert_eq!(matching.len(), 1, "{key}");
        let d = matching[0];
        assert_eq!(d.record, record_key(f.node), "{key}");
        assert_eq!((d.offset, d.size), (f.offset, f.width), "{key}");
        assert_eq!(d.ty, f.ty.kit_type(f.mask), "{key}");
        assert_eq!(d.kind, "decoded", "{key}");
        let evidence = match f.status {
            Status::Confirmed => "C",
            Status::Unconfirmed => "E",
        };
        let raw = raw_fields
            .iter()
            .find(|r| r["key"] == key.as_str())
            .unwrap();
        assert_eq!(raw["evidence"], evidence, "{key}");
        assert_eq!(raw["source"], json!(f.sources()), "{key}");
        // the mask of the dictionary is the mask of the code table, and a field without one has none
        let mask = d
            .mask
            .as_deref()
            .map(|m| u32::from_str_radix(m.trim_start_matches("0x"), 16).unwrap());
        assert_eq!(mask.unwrap_or(0), f.mask, "{key}");
    }
    assert_eq!(spec.fields.len(), fields.len());
    let mut keys: Vec<_> = spec.fields.iter().map(|d| d.key.as_str()).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), fields.len());
    for node in [38, 39, 704, 36, 35] {
        assert!(spec.record(&record_key(node)).is_some(), "{node}");
        // the name stays the first field of its node
        let first = field_specs(Some(LayoutId::FirstFamily), node)[0];
        assert!(first.name == "name" || node == 35, "{node}");
    }
    // the repeated member entries are declared in the layout module only
    assert!(spec.fields.iter().all(|d| !d.key.contains("entry")));
    assert_eq!((MEMBER_ENTRIES.start, MEMBER_ENTRIES.width), (14, 4));
    assert_eq!(SOURCE, "analysis of vendor files");
}

#[test]
fn the_statuses_and_places_are_those_of_the_request() {
    let want: [(u16, &str, usize, Status); 12] = [
        (38, "name", 0, Status::Confirmed),
        (39, "name", 0, Status::Confirmed),
        (704, "name", 4, Status::Confirmed),
        (36, "name", 0, Status::Confirmed),
        (36, "member_count", 0x20, Status::Confirmed),
        (36, "cache_first_member", 0x22, Status::Unconfirmed),
        (36, "cache_first_kind", 0x24, Status::Unconfirmed),
        (36, "cache_second_member", 0x26, Status::Unconfirmed),
        (35, "own_slot", 0, Status::Unconfirmed),
        (35, "member_count", 4, Status::Confirmed),
        (35, "data_bytes", 6, Status::Unconfirmed),
        (35, "total_size", 10, Status::Unconfirmed),
    ];
    let got = first_family_fields();
    for (node, name, offset, status) in want {
        let f = got
            .iter()
            .find(|f| f.node == node && f.name == name)
            .unwrap_or_else(|| panic!("{node} {name}"));
        assert_eq!((f.offset, f.status), (offset, status), "{node} {name}");
    }
    let r = MEMBER_ENTRIES.position;
    assert_eq!(r.holds, Holds::LogicalPosition);
    assert_eq!((r.first, r.none.len()), (1, 0));
    assert_eq!(MEMBER_ENTRIES.status, Status::Confirmed);
    // the bytes of node 35 at +2, +8 and +12 are in no declared field
    for off in [2usize, 8, 12] {
        assert!(NODE_35
            .iter()
            .all(|f| !(f.offset <= off && off < f.offset + f.width)));
    }
}

#[test]
fn the_tables_of_every_image_equal_its_manifest_entry() {
    let m = manifest();
    let mut seen = 0;
    for e in m.iter().filter(|e| e["type"] == "tables") {
        let want: Value = serde_json::from_slice(&from_hex(&e["tables_hex"])).unwrap();
        let o = if e["reveal"] == "1" {
            &REVEAL
        } else {
            &DEFAULT
        };
        assert_eq!(local(&e["file"], o)["tables"], want, "{}", e["file"]);
        seen += 1;
    }
    assert!(seen >= 6);
    for f in TABLE_IMAGES {
        assert!(!lines(&m, f, "tables").is_empty(), "{f}");
    }
}

#[test]
fn only_the_first_family_gets_tables_and_fields() {
    let m = manifest();
    let mut checked = 0;
    for file in layout_images(&m) {
        let bytes = read(&file);
        let dir = read_directory(&bytes).unwrap();
        let layout = resolve(&dir).layout;
        if layout == Some(LayoutId::FirstFamily) {
            continue;
        }
        for audience in [Audience::Local, Audience::Shared] {
            for o in [&DEFAULT, &REVEAL] {
                let doc = render(&bytes, audience, o).unwrap();
                assert!(doc.get("tables").is_none(), "{file}");
                for n in doc["modules"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|m| m["nodes"].as_array().unwrap())
                {
                    for r in n["records"].as_array().unwrap() {
                        assert!(r["fields"].as_array().unwrap().is_empty(), "{file}");
                    }
                }
            }
        }
        // the document of a record equals the one made with no declared fields
        let doc = render(&bytes, Audience::Local, &DEFAULT).unwrap();
        for (n, jn) in dir.modules.iter().flat_map(|m| &m.nodes).zip(
            doc["modules"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|m| m["nodes"].as_array().unwrap()),
        ) {
            for (r, jr) in n.records.iter().zip(jn["records"].as_array().unwrap()) {
                let base = jr["position"].as_u64().unwrap();
                let hidden = hydra_pack::secret::hidden_ranges(&dir, layout);
                let plain = render_buffer(
                    &format!("node-{}", n.table_id),
                    &[],
                    r.bytes,
                    base,
                    &hidden,
                    Audience::Local,
                    &DEFAULT,
                );
                assert_eq!(jr["unknown"], plain["unknown"], "{file}");
            }
        }
        checked += 1;
    }
    assert!(checked > 10);
    for n in [38, 39, 704, 36, 35, 42] {
        assert!(declared_fields(Some(LayoutId::OlderFamily), n).is_empty());
        assert!(declared_fields(None, n).is_empty());
        assert!(field_specs(Some(LayoutId::OlderVariantA), n).is_empty());
    }
}

#[test]
fn a_table_lists_the_live_records_in_logical_order_and_no_other() {
    let t = tables_of("dir_tables_basic.sample");
    let digital = t["digital_channels"].as_array().unwrap();
    let order: Vec<(u64, u64)> = digital
        .iter()
        .map(|e| {
            (
                e["position"].as_u64().unwrap(),
                e["index"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(order, [(1, 2), (2, 0), (3, 3)]);
    assert_eq!(field(&digital[0], "name")["value"], "ABCDEFGHIJKLMNOP");
    assert_eq!(field(&digital[1], "name")["value"], "Simplex 1");
    let text = t.to_string();
    for stale in [
        "Stale Digital",
        "Stale Analog",
        "Stale Contact",
        "Stale Zone",
    ] {
        assert!(!text.contains(stale), "{stale}");
    }
    // the stale records stay in the node listing
    let doc = local("dir_tables_basic.sample", &DEFAULT);
    let classes: Vec<&str> = doc["modules"][0]["nodes"][0]["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["class"].as_str().unwrap())
        .collect();
    assert_eq!(classes, ["live", "stale", "live", "live"]);
}

#[test]
fn a_node_with_k_zero_or_no_node_gives_an_empty_table() {
    let t = tables_of("dir_tables_edges.sample");
    assert!(t["contacts"].as_array().unwrap().is_empty());
    let doc = local("dir_tables_edges.sample", &DEFAULT);
    let contacts = doc["modules"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["node"] == 704)
        .unwrap();
    assert_eq!(contacts["records"].as_array().unwrap().len(), 2);
    assert!(!t.to_string().contains("Unlisted"));
    // an image without node 35 members for a zone still gives its tables
    let t = tables_of("dir_layout_first.sample");
    for k in ["digital_channels", "analog_channels", "contacts", "zones"] {
        assert!(t[k].is_array(), "{k}");
    }
}

#[test]
fn names_decode_up_to_the_terminator_or_16_units() {
    let t = tables_of("dir_tables_basic.sample");
    let d = &t["digital_channels"];
    assert_eq!(field(&d[0], "name")["value"], "ABCDEFGHIJKLMNOP");
    assert!(field(&d[0], "name").get("marks").is_none());
    assert_eq!(field(&d[2], "name")["value"], "Z\u{fc}rich S\u{fc}d");
    assert_eq!(field(&d[1], "name")["status"], "confirmed");
    let c = &t["contacts"];
    assert_eq!(field(&c[0], "name")["offset"], 4);
    assert_eq!(field(&c[1], "name")["value"], "Contact One");
    assert_eq!(
        field(&c[1], "name")["marks"],
        json!(["bytes_after_terminator"])
    );
    assert!(field(&c[1], "name")["after_terminator"]
        .as_str()
        .unwrap()
        .contains("41"));
}

#[test]
fn a_name_that_does_not_decode_shows_hex_and_a_mark() {
    let t = tables_of("dir_tables_values.sample");
    let d = &t["digital_channels"];
    let bad = field(&d[0], "name");
    assert_eq!(bad["marks"], json!(["not_decoded"]));
    assert!(bad["value"]["hex"].as_str().unwrap().len() == 64);
    let ctl = field(&d[1], "name");
    assert_eq!(ctl["marks"], json!(["control_character"]));
    assert!(ctl["value"]["hex"].is_string());
    let c1 = field(&t["analog_channels"][1], "name");
    assert_eq!(c1["marks"], json!(["control_character"]));
    // no raw control character in the text output, and no escaped one in a decoded text
    for audience in [Audience::Local, Audience::Shared] {
        let doc = render(&read("dir_tables_values.sample"), audience, &REVEAL).unwrap();
        let text = serde_json::to_string_pretty(&doc).unwrap();
        assert!(text.chars().all(|c| !c.is_control() || c == '\n'));
    }
    let z: Vec<&Value> = t["zones"].as_array().unwrap().iter().collect();
    assert_eq!(field(z[2], "name")["marks"], json!(["control_character"]));
    assert_eq!(field(z[3], "name")["marks"], json!(["not_decoded"]));
    // the borders of the control characters, in the name of the first live digital channel
    let mut b = read("dir_tables_basic.sample");
    let at = {
        let d = read_directory(&b).unwrap();
        let n = node_of(&d, 38);
        n.data_position as usize + n.live[0].physical * 120
    };
    for (unit, control) in [
        (0x1F_u16, true),
        (0x20, false),
        (0x7E, false),
        (0x7F, true),
        (0x80, true),
        (0x9F, true),
        (0xA0, false),
    ] {
        b[at..at + 2].copy_from_slice(&unit.to_le_bytes());
        let doc = render(&b, Audience::Local, &DEFAULT).unwrap();
        let n = field(&doc["tables"]["digital_channels"][0], "name");
        if control {
            assert_eq!(n["marks"], json!(["control_character"]), "{unit:x}");
        } else {
            assert!(n["value"].is_string(), "{unit:x}");
        }
    }
}

#[test]
fn a_value_outside_its_list_shows_the_stored_number_and_a_mark() {
    let t = tables_of("dir_tables_values.sample");
    let odd = zone(&t, "Odd Values");
    let kind = field(odd, "cache_first_kind");
    assert_eq!(
        (kind["value"].as_u64(), kind["marks"].clone()),
        (Some(2), json!(["not_known"]))
    );
    assert!(kind.get("label").is_none());
    let ffff = zone(&t, "Kind FFFF");
    assert_eq!(field(ffff, "cache_first_kind")["value"], 0xFFFF);
    assert_eq!(
        field(ffff, "cache_first_kind")["marks"],
        json!(["not_known"])
    );
    // none and known values
    assert_eq!(field(ffff, "cache_second_member")["label"], "none");
    let basic = tables_of("dir_tables_basic.sample");
    assert_eq!(
        field(zone(&basic, "Zone East"), "cache_first_kind")["label"],
        "analog"
    );
    assert_eq!(
        field(zone(&basic, "Zone West"), "cache_first_kind")["label"],
        "digital"
    );
    // a member kind of 2 shows its number and the mark
    let k = &odd["members"][2]["kind"];
    assert_eq!(
        (k["value"].as_u64(), k["marks"].clone()),
        (Some(2), json!(["not_known"]))
    );
}

#[test]
fn zones_take_their_members_from_the_list_with_the_same_physical_index() {
    let t = tables_of("dir_tables_basic.sample");
    let z = t["zones"].as_array().unwrap();
    assert_eq!(z.len(), 2);
    let east = zone(&t, "Zone East");
    assert_eq!(
        (east["position"].clone(), east["index"].clone()),
        (json!(2), json!(0))
    );
    assert_eq!(field(east, "member_count")["value"], 2);
    assert_eq!(field(east, "cache_first_member")["status"], "unconfirmed");
    assert_eq!(east["member_list"]["link"], "unconfirmed");
    assert_eq!(east["member_list"]["index"], 0);
    assert_eq!(east["members"].as_array().unwrap().len(), 2);
    // member i is read from its first stored copy: entry 2i - 1
    assert_eq!(east["members"][0]["entry_offset"], 14);
    assert_eq!(east["members"][1]["entry_offset"], 22);
    let west = zone(&t, "Zone West");
    let names: Vec<&Value> = west["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| &m["position"]["target"]["name"]["value"])
        .collect();
    assert_eq!(
        names,
        ["Simplex 1", "ABCDEFGHIJKLMNOP", "Z\u{fc}rich S\u{fc}d"]
    );
}

#[test]
fn zone_counts_are_authoritative_and_bounded_by_the_record() {
    let t = tables_of("dir_tables_edges.sample");
    let none = zone(&t, "No Members");
    assert!(none["members"].as_array().unwrap().is_empty());
    assert!(none["marks"].as_array().unwrap().is_empty());
    let full = zone(&t, "Full Zone");
    let members = full["members"].as_array().unwrap();
    assert_eq!(members.len(), 448);
    for (i, m) in members.iter().enumerate() {
        assert_eq!(m["number"], i + 1);
        assert_eq!(m["kind"]["value"], i % 2);
    }
    assert!(full["marks"].as_array().unwrap().is_empty());
    let many = zone(&t, "Too Many");
    assert_eq!(many["members"].as_array().unwrap().len(), 448);
    assert_eq!(many["marks"], json!(["count_exceeds_record"]));
    let differs = zone(&t, "Counts Differ");
    assert_eq!(differs["members"].as_array().unwrap().len(), 2);
    assert_eq!(differs["marks"], json!(["member_count_differs"]));
    let copy = zone(&t, "Copy Differs");
    assert_eq!(copy["members"][1]["marks"], json!(["copy_differs"]));
    assert_eq!(copy["members"][0]["marks"], json!([]));
    assert!(copy["marks"].as_array().unwrap().is_empty());
    assert_eq!(tables::member_fit(3598), 448);
    assert_eq!(tables::member_fit(3594), 448);
    assert_eq!(tables::member_fit(3593), 447);
    assert_eq!(tables::member_fit(13), 0);
    assert_eq!(tables::member_fit(0), 0);
    // a zone with no list at its index has no members and a mark
    let gap = tables_of("dir_tables_gap.sample");
    let lost = zone(&gap, "Lost List");
    assert!(lost["members"].as_array().unwrap().is_empty());
    assert_eq!(lost["marks"], json!(["member_list_absent"]));
    assert_eq!(lost["member_list"]["absent"], true);
}

#[test]
fn a_reference_shows_its_target_or_the_stored_number_and_the_not_resolved_mark() {
    let t = tables_of("dir_tables_values.sample");
    let odd = zone(&t, "Odd Values");
    let m = odd["members"].as_array().unwrap();
    // position 0, k + 1 (a stale record lies in the next slot), an unknown kind
    for (i, stored) in [(0, 0), (1, 3), (2, 1)] {
        assert_eq!(m[i]["position"]["value"], stored);
        assert_eq!(m[i]["position"]["not_resolved"], true);
        assert!(m[i]["position"].get("target").is_none());
    }
    // a member of an analog kind resolves in the analog table
    let ok = &m[3]["position"]["target"];
    assert_eq!(ok["table"], "analog_channels");
    assert_eq!(
        (ok["position"].clone(), ok["index"].clone()),
        (json!(1), json!(0))
    );
    assert_eq!(ok["name"]["value"], "Analog A");
    let one = &zone(&t, "Kind FFFF")["members"][0]["position"]["target"];
    assert_eq!(one["table"], "analog_channels");
    assert_eq!(one["index"], 1);
    assert!(!serde_json::to_string(&t).unwrap().contains("Stale Slot"));
    // the cache fields are numbers and are not resolved
    assert!(field(odd, "cache_first_member").get("target").is_none());
    assert!(field(odd, "cache_first_member")
        .get("not_resolved")
        .is_none());
}

#[test]
fn declared_fields_and_unknown_bytes_give_back_every_record_of_the_first_family() {
    let m = manifest();
    let mut records = 0;
    for file in first_family_images(&m) {
        let bytes = read(&file);
        let dir = read_directory(&bytes).unwrap();
        for n in dir.modules.iter().flat_map(|x| &x.nodes) {
            let fields = declared_fields(Some(LayoutId::FirstFamily), n.table_id);
            for r in &n.records {
                let d = decode_record(fields, r.bytes);
                let (back, parts) = put_back(&d, r.bytes);
                assert_eq!(back, r.bytes);
                assert!(parts.iter().all(|&p| p <= 1));
                records += 1;
            }
        }
    }
    assert!(records > 100);
    // a cut record gives an absent name, not a zero name
    let cut = decode_record(declared_fields(Some(LayoutId::FirstFamily), 38), &[7u8; 20]);
    assert_eq!(cut.fields[0].value, None);
    assert_eq!((cut.unknown[0].offset, cut.unknown[0].len), (0, 20));
    assert!(declared_fields(Some(LayoutId::FirstFamily), 38)[0].len == 32);
}

#[test]
fn a_hidden_name_shows_the_marker_also_as_the_name_of_a_target() {
    let t = tables_of("dir_tables_hidden.sample");
    for e in t["digital_channels"].as_array().unwrap() {
        let n = field(e, "name");
        assert!(rigpack_codec::secrets::is_marker(&n["value"]));
        assert_eq!(
            (n["offset"].clone(), n["length"].clone()),
            (json!(0), json!(32))
        );
    }
    let z = zone(&t, "Mixed Zone");
    let m = z["members"].as_array().unwrap();
    assert!(rigpack_codec::secrets::is_marker(
        &m[0]["position"]["target"]["name"]["value"]
    ));
    assert_eq!(m[0]["position"]["target"]["table"], "digital_channels");
    // the analog target is not hidden
    assert_eq!(m[2]["position"]["target"]["name"]["value"], "Open Analog");
    let doc = local("dir_tables_hidden.sample", &DEFAULT);
    let text = doc.to_string();
    for name in ["Alpha Hidden Net", "Bravo Quiet Link"] {
        for enc in encodings(&utf16(name)).into_iter().chain([name.to_owned()]) {
            assert!(!text.contains(&enc), "{name}");
        }
    }
    assert!(doc.get("hidden_values_included").is_none());
    let shown = local("dir_tables_hidden.sample", &REVEAL);
    assert_eq!(shown["hidden_values_included"], true);
    assert_eq!(
        field(&shown["tables"]["digital_channels"][0], "name")["value"],
        "Bravo Quiet Link"
    );
}

#[test]
fn the_bytes_with_no_known_meaning_are_hidden_and_come_back_with_reveal() {
    let file = "dir_tables_basic.sample";
    let bytes = read(file);
    let dir = read_directory(&bytes).unwrap();
    let layout = resolve(&dir).layout;
    let undecoded = tables::undecoded_ranges(&dir, layout);
    assert!(!undecoded.is_empty());
    // no declared field and no shown member entry lies inside
    for n in dir.modules.iter().flat_map(|m| &m.nodes) {
        for f in field_specs(layout, n.table_id) {
            for r in &n.records {
                let a = n.data_position + (r.index * r.bytes.len() + f.offset) as u64;
                assert!(undecoded
                    .iter()
                    .all(|&(x, y)| y <= a || a + f.width as u64 <= x));
            }
        }
    }
    let default = flatten(&local(file, &DEFAULT));
    let revealed = flatten(&local(file, &REVEAL));
    let in_u = |p: u64| undecoded.iter().any(|&(a, b)| a <= p && p < b);
    let inside = |p: &Piece| (p.0..p.0 + p.1).all(in_u);
    assert!(default.iter().any(inside));
    for p in &default {
        // a piece in a hidden range of its own (the serial number) is a marker too, so only look at the node records
        if inside(p) {
            assert_eq!(p.2, Shown::Marker);
        }
    }
    for p in revealed.iter().filter(|p| inside(p)) {
        let Shown::Content(c) = &p.2 else {
            panic!("not shown with reveal")
        };
        assert_eq!(&bytes[p.0 as usize..(p.0 + p.1) as usize], &c[..]);
    }
    // the entries after the counted ones are hidden: the shown entries are not
    let east_list = dir.modules[0].nodes[4].data_position;
    let after = east_list + 14 + 4 * 3;
    assert!(undecoded.iter().any(|&(a, b)| a <= after && after < b));
    assert!(!undecoded
        .iter()
        .any(|&(a, b)| a <= east_list + 14 && east_list + 14 < b));
    // the image is not changed
    assert_eq!(read(file), bytes);
}

/// The basic image with one more module at its end, which holds one node with no live record. `length` is the data
/// length that the node states; `data` is what the image has of it.
fn with_node(table_id: u16, header_id: u16, count: u32, length: usize, data: &[u8]) -> Vec<u8> {
    let mut b = read("dir_tables_basic.sample");
    let table = u32::from_le_bytes(b[0xC4..0xC8].try_into().unwrap()) as usize;
    let modules = b[table..table + 5 * usize::from((b[0] >> 1) & 7)].to_vec();
    let start = b.len();
    let id = 7u8;
    b[0] += 2;
    b[0xC4..0xC8].copy_from_slice(&(start as u32 + 26).to_le_bytes());
    // the module header and its node table
    let node_offset = 6 + modules.len() as u32 + 5;
    b.extend((u32::from(id) << 5 | 1 << 16).to_le_bytes());
    b.extend([0; 8]);
    b.extend((node_offset + 22 + length as u32).to_le_bytes());
    b.extend(20u32.to_le_bytes());
    b.extend(table_id.to_le_bytes());
    b.extend(node_offset.to_le_bytes());
    // the module table
    b.extend(modules);
    b.push(id);
    b.extend((start as u32 - 0xC8).to_le_bytes());
    // the node header, then its data up to the image end
    b.extend((u32::from(header_id) | count << 16).to_le_bytes());
    b.extend([0; 10]);
    b.extend((length as u32).to_le_bytes());
    b.extend([0; 4]);
    b.extend(data);
    b
}

#[test]
fn the_undecoded_bytes_of_each_of_the_five_nodes_are_hidden_also_outside_a_whole_record() {
    // the record length and the declared fields (offset, width), written out here and not taken from the pack
    let nodes = [
        (38, 120, vec![(0, 32)]),
        (39, 100, vec![(0, 32)]),
        (704, 160, vec![(4, 32)]),
        (
            36,
            40,
            vec![(0, 32), (0x20, 2), (0x22, 2), (0x24, 2), (0x26, 2)],
        ),
        (35, 3598, vec![(0, 2), (4, 2), (6, 2), (10, 2)]),
    ];
    for (id, len, mut fields) in nodes {
        if [38, 39, 704].contains(&id) {
            // the fields of the three big nodes: their places are those of the pack, as no field is partly declared
            fields = field_specs(Some(LayoutId::FirstFamily), id)
                .iter()
                .map(|f| (f.offset, f.width))
                .collect();
        }
        let data: Vec<u8> = (0..2 * len + 1)
            .map(|i| (i * 7 + i / 256) as u8 | 1)
            .collect();
        let cut = len + len / 2;
        // table id, header id, record count, stated length, bytes in the image, whole records with declared fields
        for (table_id, header_id, count, length, have, whole) in [
            (id, id, 0, len, len, 0),
            (id, id, 2, 2 * len + 1, 2 * len + 1, 0),
            (id, id, 2, 2 * len, cut, 1),
            (900, id, 1, len, len, 0),
            (900, id, 0, len, len, 0),
        ] {
            let case = format!("{table_id} {header_id} {count} {length}");
            let b = with_node(table_id, header_id, count, length, &data[..have]);
            let start = b.len() - have;
            assert_eq!(
                resolve(&read_directory(&b).unwrap()).layout,
                Some(LayoutId::FirstFamily),
                "{case}"
            );
            let shown = |o: &Options| {
                let pieces = flatten(&render(&b, Audience::Local, o).unwrap());
                let mut by_byte = vec![None; b.len()];
                for (at, n, s) in pieces {
                    for i in 0..n as usize {
                        let v = match &s {
                            Shown::Content(c) => Some(c[i]),
                            _ => None,
                        };
                        // each byte is covered once
                        assert!(by_byte[at as usize + i].replace(v).is_none(), "{case}");
                    }
                }
                by_byte
            };
            let (default, revealed) = (shown(&DEFAULT), shown(&REVEAL));
            for i in 0..have {
                let declared =
                    i < whole * len && fields.iter().any(|&(o, w)| (o..o + w).contains(&(i % len)));
                // a byte with some unknown bits is hidden as a whole in the flat view
                let partial = declared && {
                    let rec = &b[start + i / len * len..][..len];
                    let d = decode_record(declared_fields(Some(LayoutId::FirstFamily), id), rec);
                    d.unknown_bits.iter().any(|u| u.offset == i % len)
                };
                // the digit bytes behind the length of a phone number are hidden too
                let tail = declared && id == 704 && {
                    let rec = &b[start + i / len * len..][..len];
                    (0x30 + hydra_pack::layout::phone_used(rec[0x2F])..0x40).contains(&(i % len))
                };
                let want = (declared && !partial && !tail).then_some(b[start + i]);
                assert_eq!(default[start + i], Some(want), "{case}: byte {i}");
                assert_eq!(
                    revealed[start + i],
                    Some(Some(b[start + i])),
                    "{case}: byte {i}"
                );
            }
        }
    }
}

#[test]
fn a_hidden_zone_node_hides_the_count_the_members_and_their_targets() {
    // a node header with the id of a listed node hides the whole node
    let hidden = |id: u16| {
        let mut b = read("dir_tables_basic.sample");
        let at = node_of(&read_directory(&b).unwrap(), id).position as usize;
        let word = u16::from_le_bytes([b[at], b[at + 1]]) & !0x7FF | 8;
        b[at..at + 2].copy_from_slice(&word.to_le_bytes());
        render(&b, Audience::Local, &DEFAULT).unwrap()["tables"].clone()
    };
    let is_marker = rigpack_codec::secrets::is_marker;
    let t = hidden(36);
    for z in t["zones"].as_array().unwrap() {
        assert!(is_marker(&field(z, "member_count")["value"]));
        assert_eq!(z["marks"], json!(["members_hidden"]));
        assert_eq!(z["members"], json!([]));
    }
    let t = hidden(35);
    let members = zone(&t, "Zone East")["members"].as_array().unwrap();
    assert_eq!(members.len(), 2);
    for m in members {
        assert!(is_marker(&m["position"]["value"]) && is_marker(&m["kind"]["value"]));
        assert!(m["position"].get("target").is_none());
        assert!(m["position"].get("not_resolved").is_none());
    }
}

fn shared_text(file: &str, reveal: &Options) -> String {
    render(&read(file), Audience::Shared, reveal)
        .unwrap()
        .to_string()
}

#[test]
fn shared_output_has_no_tables_and_no_content_of_a_declared_field() {
    let m = manifest();
    let names = [
        "Simplex 1",
        "ABCDEFGHIJKLMNOP",
        "Zone East",
        "Zone West",
        "Contact One",
        "Analog Calling",
        "Digital A",
        "Open Analog",
        "Alpha Hidden Net",
        "Mixed Zone",
        "Odd Values",
    ];
    for file in first_family_images(&m) {
        for o in [&DEFAULT, &REVEAL] {
            let doc = render(&read(&file), Audience::Shared, o).unwrap();
            assert!(doc.get("tables").is_none(), "{file}");
            let text = doc.to_string();
            for name in names {
                for enc in encodings(&utf16(name))
                    .into_iter()
                    .chain([name.to_owned(), hex(name.as_bytes())])
                {
                    assert!(!text.contains(&enc), "{file}: {name}");
                }
            }
            for n in doc["modules"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|m| m["nodes"].as_array().unwrap())
            {
                for r in n["records"].as_array().unwrap() {
                    for f in r["fields"].as_array().unwrap() {
                        assert!(f.get("hex").is_none() && f.get("value").is_none(), "{file}");
                    }
                }
            }
        }
    }
    // two images that differ only in the content of records give equal shared output
    let a = read("dir_tables_basic.sample");
    let dir = read_directory(&a).unwrap();
    let mut b = a.clone();
    for n in dir.modules.iter().flat_map(|m| &m.nodes) {
        if [38, 39, 704, 36].contains(&n.table_id) {
            for r in &n.records {
                let at = n.data_position as usize + r.index * r.bytes.len();
                for i in 0..8 {
                    b[at + i] ^= 0x5A;
                }
            }
        }
    }
    assert_ne!(a, b);
    for o in [&DEFAULT, &REVEAL] {
        let da = render(&a, Audience::Shared, o).unwrap();
        let db = render(&b, Audience::Shared, o).unwrap();
        assert_eq!(da, db);
    }
    assert!(!shared_text("dir_tables_basic.sample", &DEFAULT).contains("tables"));
}

#[test]
fn local_output_keeps_every_other_member_with_place_and_length() {
    let doc = local("dir_tables_basic.sample", &DEFAULT);
    for k in [
        "audience",
        "layout",
        "findings",
        "hidden_ranges",
        "header",
        "modules",
        "tables",
    ] {
        assert!(doc.get(k).is_some(), "{k}");
    }
    let r = &doc["modules"][0]["nodes"][0]["records"][0];
    assert_eq!(r["length"], 120);
    assert!(r["position"].is_u64() && r["index"].is_u64());
    assert_eq!(r["fields"][0]["status"], "confirmed");
    assert_eq!(r["fields"][0]["value"], "Simplex 1");
}

#[test]
fn damaged_images_give_a_document_or_a_refusal_and_never_panic() {
    let m = manifest();
    let mut count = 0;
    for file in TABLE_IMAGES {
        let bytes = read(file);
        let dir = read_directory(&bytes).unwrap();
        let live: usize = dir
            .modules
            .iter()
            .flat_map(|m| &m.nodes)
            .map(|n| n.live.len())
            .sum();
        let t = tables_of(file);
        let entries: usize = ["digital_channels", "analog_channels", "contacts", "zones"]
            .iter()
            .map(|k| t[k].as_array().unwrap().len())
            .sum();
        assert!(entries <= live, "{file}");
        for cut in (0..bytes.len()).step_by(1499) {
            let _ = render(&bytes[..cut], Audience::Local, &REVEAL);
            let _ = render(&bytes[..cut], Audience::Shared, &DEFAULT);
        }
        for i in (0..bytes.len()).step_by(283) {
            for v in [0x01u8, 0xFF, 0x80] {
                let mut b = bytes.clone();
                b[i] ^= v;
                for o in [&DEFAULT, &REVEAL] {
                    if let Ok(doc) = render(&b, Audience::Local, o) {
                        if let Some(t) = doc.get("tables") {
                            let n: usize =
                                ["digital_channels", "analog_channels", "contacts", "zones"]
                                    .iter()
                                    .map(|k| t[k].as_array().unwrap().len())
                                    .sum();
                            let d = read_directory(&b).unwrap();
                            let live: usize = d
                                .modules
                                .iter()
                                .flat_map(|m| &m.nodes)
                                .map(|n| n.live.len())
                                .sum();
                            assert!(n <= live);
                        }
                    }
                    count += 1;
                }
            }
        }
    }
    assert!(count > 100);
    assert!(first_family_images(&m).len() > 10);
}

#[test]
fn the_new_types_show_no_record_byte_in_debug_and_the_module_does_no_io() {
    let bytes = read("dir_tables_basic.sample");
    let dir = read_directory(&bytes).unwrap();
    let text = format!("{dir:?} {:?}", first_family_fields());
    for n in dir.modules.iter().flat_map(|m| &m.nodes) {
        for r in &n.records {
            for c in chunks8(r.bytes) {
                for enc in encodings(c) {
                    assert!(!text.contains(&enc));
                }
            }
        }
    }
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tables");
    for entry in std::fs::read_dir(src).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        for banned in [
            "std::fs",
            "std::net",
            "std::process",
            "std::io",
            "nusb",
            "rigpack_io",
            "println!",
            "dbg!",
        ] {
            assert!(!text.contains(banned), "{banned}");
        }
    }
}

#[test]
fn the_generator_makes_the_images_of_the_spec() {
    let m = manifest();
    for f in TABLE_IMAGES {
        assert!(
            m.iter().any(|e| e["type"] == "image" && e["file"] == f),
            "{f}"
        );
        assert!(!hex(&read(f)).is_empty());
    }
    let src = std::fs::read_to_string(dir().join("generate.py")).unwrap();
    assert!(!src.contains("hydra_pack") && !src.contains("import hytera"));
    assert!(!src.contains("fields.json"));
}

// ---- the channel and contact fields (H10.1, H10.14 to H10.19) -----------------------------------------------------

const NO_HIDE: Hide<'static> = Hide {
    ranges: &[],
    reveal: false,
};

fn spec_of(node: u16, name: &str) -> FieldSpec {
    *field_specs(Some(LayoutId::FirstFamily), node)
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("{node} {name}"))
}

fn record_len(node: u16) -> usize {
    match node {
        38 => 120,
        39 => 100,
        _ => 160,
    }
}

/// A zero record of a node with `bytes` at `offset`.
fn rec_with(node: u16, offset: usize, bytes: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; record_len(node)];
    r[offset..offset + bytes.len()].copy_from_slice(bytes);
    r
}

fn doc_of(node: u16, name: &str, rec: &[u8]) -> Value {
    tables::field_json(&spec_of(node, name), rec, 0, &NO_HIDE)
}

/// The document of a field that holds the stored number `n` (little endian, in the bits of its mask).
fn doc_n(node: u16, name: &str, n: u32) -> Value {
    let s = spec_of(node, name);
    let shifted = if s.mask == 0 {
        n
    } else {
        n << s.mask.trailing_zeros()
    };
    doc_of(
        node,
        name,
        &rec_with(node, s.offset, &shifted.to_le_bytes()[..s.width]),
    )
}

fn marks(v: &Value) -> Vec<&str> {
    v.get("marks")
        .map(|m| {
            m.as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap())
                .collect()
        })
        .unwrap_or_default()
}

/// The bits of each byte of a node that the declared fields hold.
fn coverage(node: u16) -> Vec<u8> {
    let mut c = vec![0u8; record_len(node)];
    for f in field_specs(Some(LayoutId::FirstFamily), node) {
        for i in 0..f.width {
            c[f.offset + i] |= if f.mask == 0 {
                0xFF
            } else {
                (f.mask >> (8 * i)) as u8
            };
        }
    }
    c
}

#[test]
fn each_row_of_the_request_is_a_field_at_its_place_with_its_status() {
    // (node, name, offset, width, mask, unconfirmed, also seen in vendor files)
    let rows: [(u16, &str, usize, usize, u32, bool, bool); 14] = [
        (38, "receive_only", 0x21, 1, 0x01, false, false),
        (38, "power", 0x21, 1, 0x06, false, false),
        (38, "receive_frequency", 0x24, 4, 0, false, true),
        (38, "colour_code", 0x31, 1, 0x0F, false, false),
        (38, "transmit_contact", 0x32, 2, 0, false, true),
        (38, "duplex_flag", 0x39, 1, 0x40, true, true),
        (38, "mixed_receive_dcs", 0x52, 2, 0x0FFF, false, true),
        (38, "location_revert_channel", 0x3E, 2, 0, true, false),
        (39, "receive_tone", 0x2C, 2, 0, false, true),
        (39, "signalling", 0x3D, 1, 0x0F, false, false),
        (39, "duplex_copy", 0x43, 1, 0x08, true, true),
        (704, "call_type", 0x24, 1, 0, false, false),
        (704, "call_id", 0x28, 4, 0, false, false),
        (704, "phone_number", 0x2F, 17, 0, true, true),
    ];
    for (node, name, offset, width, mask, unconfirmed, files) in rows {
        let f = spec_of(node, name);
        assert_eq!((f.offset, f.width, f.mask), (offset, width, mask), "{name}");
        assert_eq!(f.status == Status::Unconfirmed, unconfirmed, "{name}");
        assert_eq!(f.sources().contains(&"vendor-file"), files, "{name}");
        assert!(f.sources().contains(&"vendor-program"), "{name}");
    }
    // the places that no table row names are in no field
    let digital = coverage(38);
    for at in [
        0x20, 0x22, 0x23, 0x3D, 0x45, 0x47, 0x4C, 0x4D, 0x51, 0x5F, 0x61, 0x67, 0x6D, 0x6E, 0x6F,
    ] {
        assert_eq!(digital[at], 0, "digital +{at:#x}");
    }
    for (at, free) in [
        (0x37, 0xF0),
        (0x3A, 0x80),
        (0x44, 0xF8),
        (0x46, 0xF8),
        (0x4B, 0x80),
        (0x58, 0xF0),
        (0x5B, 0xF0),
        (0x60, 0xF0),
    ] {
        assert_eq!(!digital[at], free, "digital +{at:#x}");
    }
    let analog = coverage(39);
    assert_eq!((!analog[0x43], !analog[0x45]), (0x11, 0x86));
    assert!(analog[0x4C..].iter().all(|&b| b == 0));
    let contact = coverage(704);
    assert!(
        contact[0x26..0x28].iter().all(|&b| b == 0) && contact[0x2C..0x2F].iter().all(|&b| b == 0)
    );
    assert_eq!(!contact[0x25], 0xF7);
    assert!(contact[0x40..].iter().all(|&b| b == 0));
    // the unconfirmed values and the name first
    for node in [38, 39, 704] {
        assert_eq!(
            field_specs(Some(LayoutId::FirstFamily), node)[0].name,
            "name"
        );
    }
    for name in [
        "location_revert_channel",
        "registration_revert_channel",
        "battery_revert_channel",
    ] {
        assert_eq!(spec_of(38, name).status, Status::Unconfirmed);
    }
}

#[test]
fn a_bit_field_shows_its_own_bits_and_each_listed_value() {
    let p = doc_n(38, "power", 1);
    assert_eq!(
        (p["offset"].clone(), p["length"].clone(), p["mask"].clone()),
        (json!(0x21), json!(1), json!(6))
    );
    for (n, label) in [(0, "high"), (1, "middle"), (2, "low")] {
        assert_eq!(doc_n(38, "power", n)["label"], label);
    }
    assert_eq!(marks(&doc_n(38, "power", 3)), ["not_known"]);
    let d = doc_n(38, "mixed_receive_dcs", 0x039);
    assert_eq!(
        (d["length"].clone(), d["mask"].clone()),
        (json!(2), json!(0x0FFF))
    );
    // every listed value of every bit field, with all other bits of the record set
    for node in [38, 39, 704] {
        for f in field_specs(Some(LayoutId::FirstFamily), node) {
            if f.mask == 0 || f.values.is_empty() {
                continue;
            }
            for (v, label) in f.values {
                let mut rec = vec![0xFFu8; record_len(node)];
                let shifted = u32::from(*v) << f.mask.trailing_zeros();
                for i in 0..f.width {
                    let m = (f.mask >> (8 * i)) as u8;
                    rec[f.offset + i] = (rec[f.offset + i] & !m) | ((shifted >> (8 * i)) as u8 & m);
                }
                assert_eq!(doc_of(node, f.name, &rec)["label"], *label, "{}", f.name);
            }
        }
    }
    // two fields of one byte show only their own bits
    let rec = rec_with(38, 0x21, &[0b0111_1001]);
    assert_eq!(doc_of(38, "receive_only", &rec)["label"], "on");
    assert_eq!(doc_of(38, "power", &rec)["label"], "high");
    assert_eq!(doc_of(38, "ip_transit_slot", &rec)["label"], "slot 2");
    assert_eq!(
        doc_of(38, "receive_only", &rec_with(38, 0x21, &[0xFE]))["label"],
        "off"
    );
    // the high 4 bits of +0x5B do not change the value of the DCS field
    for hi in [0u8, 0xF0] {
        assert_eq!(
            doc_of(38, "mixed_receive_dcs", &rec_with(38, 0x52, &[0x39, 0x00]))["value"],
            0x039
        );
        let mut r = rec_with(38, 0x5A, &[0x39, hi]);
        r[0x5C] = 0;
        assert_eq!(doc_of(38, "mixed_transmit_dcs", &r)["value"], 0x039);
    }
}

#[test]
fn unknown_bits_and_a_short_record_give_back_every_byte() {
    let fields = declared_fields(Some(LayoutId::FirstFamily), 38);
    let rec: Vec<u8> = (0..120u32).map(|i| (i * 37 + 11) as u8).collect();
    let d = decode_record(fields, &rec);
    assert!(d
        .unknown_bits
        .iter()
        .any(|u| u.offset == 0x37 && u.mask == 0xF0));
    let (back, parts) = put_back(&d, &rec);
    assert_eq!(back, rec);
    assert!(parts.iter().all(|&p| p == 0));
    // byte +0x26 of a contact has no field, and +0x25 has one bit field
    let contact = decode_record(
        declared_fields(Some(LayoutId::FirstFamily), 704),
        &[7u8; 160],
    );
    assert!(contact
        .unknown
        .iter()
        .any(|s| s.offset <= 0x26 && 0x26 < s.offset + s.len));
    assert!(contact.unknown_bits.iter().all(|u| u.offset != 0x26));
    assert!(contact
        .unknown_bits
        .iter()
        .any(|u| (u.offset, u.mask) == (0x25, 0xF7)));
    // a short record: each field that does not fit is absent and the rest is unknown
    for len in [0usize, 1, 0x20, 0x25, 0x37, 0x38, 0x52, 0x75] {
        let short = &rec[..len];
        let d = decode_record(fields, short);
        for f in &d.fields {
            assert_eq!(
                f.value.is_some(),
                f.offset + f.len <= len,
                "{} at {len}",
                f.name
            );
        }
        let (back, parts) = put_back(&d, short);
        assert_eq!(back, short);
        assert!(parts.iter().all(|&p| p == 0));
    }
}

/// The local document of an image after `f` changed the bytes of the records.
fn with_records(file: &str, f: impl Fn(u16, &mut [u8], bool)) -> Vec<u8> {
    let bytes = read(file);
    let dir = read_directory(&bytes).unwrap();
    let mut out = bytes.clone();
    for n in dir.modules.iter().flat_map(|m| &m.nodes) {
        for r in &n.records {
            let at = (n.data_position as usize) + r.index * r.bytes.len();
            let live = n.live.iter().any(|l| l.physical == r.index);
            f(n.table_id, &mut out[at..at + r.bytes.len()], live);
        }
    }
    out
}

/// Set or clear every unknown bit of every live record of the five nodes, and the digit bytes behind a phone length.
fn unknown_bits_to(file: &str, set: bool) -> Vec<u8> {
    with_records(file, |node, rec, live| {
        // a record that is not live shows its class, which depends on its bytes
        if ![38u16, 39, 704].contains(&node) || !live {
            return;
        }
        let unknown_bits =
            decode_record(declared_fields(Some(LayoutId::FirstFamily), node), rec).unknown_bits;
        for u in unknown_bits {
            rec[u.offset] = if set {
                rec[u.offset] | u.mask
            } else {
                rec[u.offset] & !u.mask
            };
        }
        if node == 704 {
            let used = hydra_pack::layout::phone_used(rec[0x2F]);
            for b in &mut rec[0x30 + used..0x40] {
                *b = if set { 0xFF } else { 0 };
            }
        }
    })
}

#[test]
fn unknown_bits_are_hidden_like_unknown_bytes_and_come_back_with_reveal() {
    for file in ["dir_fields_basic.sample", "show_fields_basic.sample"] {
        let (set, clear) = (unknown_bits_to(file, true), unknown_bits_to(file, false));
        assert_ne!(set, clear);
        for audience in [Audience::Local, Audience::Shared] {
            let a = render(&set, audience, &DEFAULT).unwrap();
            let b = render(&clear, audience, &DEFAULT).unwrap();
            assert_eq!(a, b, "{file}");
        }
        let copy = set.clone();
        let shown = render(&set, Audience::Local, &REVEAL).unwrap();
        assert_eq!(set, copy, "the image buffer does not change");
        // with reveal, the set bits show with their offset and their mask
        let mut bits = 0;
        let mut stored = 0;
        for n in shown["modules"][0]["nodes"].as_array().unwrap() {
            for r in n["records"].as_array().unwrap() {
                for u in r["unknown_bits"].as_array().into_iter().flatten() {
                    if r["class"] != "live" {
                        continue;
                    }
                    let mask = u["mask"].as_u64().unwrap() as u8;
                    let hex = u["unknown_hex"].as_str().unwrap();
                    assert_eq!(u8::from_str_radix(hex, 16).unwrap(), mask, "{file}");
                    bits += 1;
                }
                // the stored form of a bit field holds its own bits only
                for f in r["fields"].as_array().unwrap() {
                    if let (Some(m), Some(h)) = (f.get("mask"), f["hex"].as_str()) {
                        let m = m.as_u64().unwrap() as u32;
                        for (i, b) in from_hex(h).iter().enumerate() {
                            assert_eq!(u32::from(*b) & !(m >> (8 * i)) & 0xFF, 0);
                        }
                        stored += 1;
                    }
                }
            }
        }
        assert!(bits > 20 && stored > 100, "{file}");
        // without reveal, each entry shows the marker
        let hidden = render(&set, Audience::Local, &DEFAULT).unwrap();
        let text = hidden.to_string();
        assert!(!text.contains("\"unknown_hex\":\"f"), "{file}");
        for n in hidden["modules"][0]["nodes"].as_array().unwrap() {
            for r in n["records"].as_array().unwrap() {
                for u in r["unknown_bits"].as_array().into_iter().flatten() {
                    assert!(rigpack_codec::secrets::is_marker(&u["unknown_hex"]));
                }
            }
        }
    }
}

#[test]
fn a_number_shows_its_value_and_its_unit_and_a_value_outside_its_range_is_not_known() {
    let t = doc_n(38, "transmit_timeout", 3);
    assert_eq!(
        (t["value"].clone(), t["unit"].clone(), t["stored"].clone()),
        (json!(15), json!("s"), json!(3))
    );
    let t = doc_n(38, "transmit_timeout", 0);
    assert_eq!(
        (t["label"].clone(), t["stored"].clone()),
        (json!("no limit"), json!(0))
    );
    let r = doc_n(38, "rssi_threshold", 124);
    assert_eq!(
        (r["value"].clone(), r["unit"].clone(), r["stored"].clone()),
        (json!(-124), json!("dBm"), json!(124))
    );
    // the request gives -124 to -80: the stored numbers 80 to 124 decode, and 79 and 125 do not
    assert_eq!(doc_n(38, "rssi_threshold", 80)["value"], -80);
    for n in [79, 125] {
        let r = doc_n(38, "rssi_threshold", n);
        assert_eq!(
            (r["value"].clone(), r["stored"].clone()),
            (json!(n), json!(n))
        );
        assert_eq!(marks(&r), ["not_known"]);
        assert!(r.get("label").is_none() && r.get("unit").is_none());
    }
    for (name, n, known) in [
        ("slot1_report_step", 120, true),
        ("slot1_report_step", 1860, true),
        ("slot1_report_step", 1920, false),
        ("slot1_report_step", 150, false),
        ("slot2_report_interval", 3, true),
        ("slot2_report_interval", 1200, true),
        ("slot2_report_interval", 1201, false),
        ("timeout_pre_alert", 10, true),
        ("timeout_pre_alert", 11, false),
        ("timeout_rekey", 60, true),
        ("timeout_rekey", 61, false),
        ("slot1_channel_load", 67, true),
        ("slot1_channel_load", 68, false),
        ("colour_code", 15, true),
    ] {
        let d = doc_n(38, name, n);
        assert_eq!(marks(&d) == ["not_known"], !known, "{name} {n}");
        assert_eq!(d["value"], n, "{name} {n}");
        assert_eq!(
            d.get("unit").is_some(),
            known && name != "colour_code",
            "{name} {n}"
        );
    }
    assert_eq!(doc_n(38, "slot1_report_step", 120)["unit"], "ms");
    for (n, label) in [(0, "private"), (1, "group"), (2, "all")] {
        assert_eq!(doc_n(704, "call_type", n)["label"], label);
    }
    let c = doc_n(704, "call_type", 16);
    assert_eq!(
        (c["value"].clone(), marks(&c)),
        (json!(16), vec!["not_known"])
    );
    assert!(c.get("label").is_none());
    assert_eq!(doc_n(38, "channel_spacing", 0)["label"], "6.25 kHz");
    for n in [1, 2, 3] {
        assert_eq!(marks(&doc_n(38, "channel_spacing", n)), ["not_known"]);
    }
    // every field decodes at its maximum, and in records of 0xFF, without a panic
    for node in [38, 39, 704] {
        for f in field_specs(Some(LayoutId::FirstFamily), node) {
            let full = vec![0xFFu8; record_len(node)];
            let d = tables::field_json(f, &full, 0, &NO_HIDE);
            assert!(d.get("value").is_some(), "{}", f.name);
            let top = if f.mask == 0 {
                u32::MAX >> (32 - 8 * f.width.min(4))
            } else {
                f.mask >> f.mask.trailing_zeros()
            };
            if f.ty != ValueType::Phone && f.ty != ValueType::Name {
                let _ = doc_n(node, f.name, top);
            }
        }
    }
}

#[test]
fn a_frequency_is_an_integer_in_hz_and_zero_and_all_ones_have_no_meaning() {
    for n in [438_500_000u32, 0, u32::MAX] {
        for name in ["receive_frequency", "transmit_frequency"] {
            let d = doc_n(38, name, n);
            assert_eq!(
                (d["value"].clone(), d["unit"].clone()),
                (json!(n), json!("Hz"))
            );
            assert!(d.get("marks").is_none() && d.get("label").is_none());
        }
        assert_eq!(doc_n(39, "receive_frequency", n)["value"], n);
    }
    let d = doc_n(38, "receive_frequency", 438_500_000);
    assert!(d.to_string().contains("438500000"));
    for src in [
        include_str!("../src/tables/mod.rs"),
        include_str!("../src/layout/mod.rs"),
    ] {
        assert!(!src.contains("f32") && !src.contains("f64"));
    }
}

#[test]
fn a_tone_shows_its_kind_and_its_value() {
    let ctcss = doc_n(39, "receive_tone", (1 << 14) | 885);
    assert_eq!(
        (ctcss["label"].clone(), ctcss["text"].clone()),
        (json!("CTCSS"), json!("CTCSS 88.5 Hz"))
    );
    assert_eq!(ctcss["value"], 885);
    let dcs = doc_n(39, "transmit_tone", (2 << 14) | 754);
    assert_eq!(
        (dcs["label"].clone(), dcs["text"].clone()),
        (json!("DCS"), json!("DCS 754"))
    );
    for bad in [758, 1000] {
        let d = doc_n(39, "receive_tone", (2 << 14) | bad);
        assert_eq!(
            (d["value"].clone(), marks(&d)),
            (json!(bad), vec!["not_known"])
        );
        assert!(d.get("text").is_none());
    }
    assert_eq!(doc_n(39, "receive_tone", 0)["label"], "none");
    let inv = doc_n(39, "receive_tone", (3 << 14) | 23);
    assert_eq!(
        (inv["label"].clone(), inv["text"].clone()),
        (json!("DCS inverted"), json!("DCS inverted 023"))
    );
    // the digital forms: the DCS code is a binary number, and the tone kind is a field of its own
    let d = doc_n(38, "mixed_receive_dcs", 0x039);
    assert_eq!(d["text"], "071");
    assert_eq!(doc_n(38, "mixed_receive_dcs", 0o777)["text"], "777");
    assert_eq!(
        marks(&doc_n(38, "mixed_transmit_dcs", 0o1000)),
        ["not_known"]
    );
    let mut rec = rec_with(38, 0x50, &[0b0000_0110]);
    rec[0x54..0x56].copy_from_slice(&885u16.to_le_bytes());
    assert_eq!(doc_of(38, "mixed_receive_tone_kind", &rec)["label"], "none");
    assert_eq!(doc_of(38, "mixed_receive_ctcss", &rec)["text"], "88.5 Hz");
    assert_eq!(doc_of(38, "mixed_receive_ctcss", &rec)["value"], 885);
}

#[test]
fn references_to_tables_that_are_not_decoded_show_numbers_only() {
    for (node, name) in [
        (38, "receive_group"),
        (38, "emergency_system"),
        (38, "list"),
        (39, "scan_list"),
    ] {
        let none = doc_n(node, name, 0);
        assert_eq!(
            (none["label"].clone(), none.get("marks")),
            (json!("none"), None)
        );
        let d = doc_n(node, name, 3);
        assert_eq!(
            (d["value"].clone(), marks(&d)),
            (json!(3), vec!["target_not_decoded"])
        );
        assert!(d.get("target").is_none() && d.get("not_resolved").is_none());
    }
    for kind in [1u32, 2] {
        let k = doc_n(38, "list_kind", kind);
        assert_eq!(
            k["label"],
            if kind == 1 { "scan list" } else { "roam list" }
        );
    }
    for (node, name) in [
        (704, "previous"),
        (704, "next"),
        (39, "emergency_system_position"),
        (39, "receive_signalling_system"),
    ] {
        let d = doc_n(node, name, 5);
        assert_eq!(d["value"], 5);
        assert!(
            d.get("marks").is_none()
                && d.get("target").is_none()
                && d.get("not_resolved").is_none()
        );
    }
    for name in [
        "location_revert_channel",
        "registration_revert_channel",
        "battery_revert_channel",
    ] {
        assert_eq!(doc_n(38, name, 0)["label"], "none");
        assert_eq!(doc_n(38, name, 65535)["label"], "this channel");
        let d = doc_n(38, name, 5);
        assert_eq!(
            (d["value"].clone(), marks(&d)),
            (json!(5), vec!["not_resolved"])
        );
        assert!(d.get("label").is_none() && d.get("target").is_none());
    }
}

#[test]
fn a_phone_number_has_a_length_and_digits_and_hides_the_digits_behind_its_length() {
    let phone = |len: u8, digits: &[u8]| {
        let mut b = vec![len];
        b.extend_from_slice(digits);
        b.resize(17, 3);
        doc_of(704, "phone_number", &rec_with(704, 0x2F, &b))
    };
    assert_eq!(phone(0, &[])["value"], "");
    assert_eq!(phone(1, &[7])["value"], "7");
    let all: Vec<u8> = (0..16).map(|i| (i % 10) as u8).collect();
    assert_eq!(phone(16, &all)["value"], "0123456789012345");
    for d in [phone(17, &all), phone(3, &[1, 10, 3])] {
        assert_eq!(marks(&d), ["not_known"]);
        assert!(d["value"].is_number());
    }
    assert_eq!(spec_of(704, "phone_number").status, Status::Unconfirmed);
    // a digit of 10 behind the length is not looked at
    assert_eq!(phone(2, &[1, 2, 10])["value"], "12");
    // the digits behind the length are hidden, also when the length is above 16, and reveal shows them
    let img = with_records("dir_fields_basic.sample", |node, rec, _| {
        if node == 704 {
            let used = hydra_pack::layout::phone_used(rec[0x2F]);
            rec[0x30 + used..0x40].fill(0x55);
        }
    });
    let doc = render(&img, Audience::Local, &DEFAULT).unwrap();
    let shown = render(&img, Audience::Local, &REVEAL).unwrap();
    let node = |d: &Value| {
        d["modules"][0]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["node"] == 704)
            .unwrap()
            .clone()
    };
    for (r, rr) in node(&doc)["records"]
        .as_array()
        .unwrap()
        .iter()
        .zip(node(&shown)["records"].as_array().unwrap())
    {
        let (f, g) = (field(r, "phone_number"), field(rr, "phone_number"));
        if f.get("absent").is_some() {
            continue;
        }
        let own = f["hex"].as_str().unwrap().len() / 2;
        assert!(own <= 17 && !f["hex"].as_str().unwrap().contains("5555"));
        assert!(own == 17 || rigpack_codec::secrets::is_marker(&f["tail_hex"]));
        assert_eq!(
            g["tail_hex"].as_str().map(str::len).unwrap_or(0),
            (17 - own) * 2
        );
    }
    assert!(!doc.to_string().contains("5555"));
}

fn node_pos(file: &str, node: u16) -> usize {
    node_of(&read_directory(&read(file)).unwrap(), node).data_position as usize
}

#[test]
fn a_transmit_contact_resolves_only_to_a_live_contact_by_its_physical_slot() {
    let file = "dir_fields_basic.sample";
    let at = node_pos(file, 38) + 0x32;
    let with_slot = |slot: u16, hide: bool| {
        let mut b = read(file);
        b[at..at + 2].copy_from_slice(&slot.to_le_bytes());
        if hide {
            let p = node_of(&read_directory(&b).unwrap(), 704).position as usize;
            let word = u16::from_le_bytes([b[p], b[p + 1]]) & !0x7FF | 8;
            b[p..p + 2].copy_from_slice(&word.to_le_bytes());
        }
        let t = render(&b, Audience::Local, &DEFAULT).unwrap();
        (
            field(&t["tables"]["digital_channels"][0], "transmit_contact").clone(),
            t.to_string(),
        )
    };
    let (live, _) = with_slot(3, false);
    assert_eq!(live["target"]["table"], "contacts");
    assert_eq!(
        (
            live["target"]["index"].clone(),
            live["target"]["position"].clone()
        ),
        (json!(2), json!(3))
    );
    assert_eq!(live["target"]["name"]["value"], "Contact 2");
    assert_eq!(with_slot(0, false).0["label"], "none");
    for slot in [6, 7, 8, 20, 65535] {
        let (d, text) = with_slot(slot, false);
        assert_eq!(d["value"], slot);
        assert_eq!(d["not_resolved"], true);
        assert!(d.get("target").is_none(), "{slot}");
        // the tables hold no name of a record that is not live
        let doc: Value = serde_json::from_str(&text).unwrap();
        assert!(
            !doc["tables"].to_string().contains("Stale Contact"),
            "{slot}"
        );
    }
    let (hidden, _) = with_slot(1, true);
    assert!(rigpack_codec::secrets::is_marker(
        &hidden["target"]["name"]["value"]
    ));
    // the contacts node has no live count: its slot is unlisted
    let t = tables_of("dir_fields_unlisted.sample");
    let d = field(&t["digital_channels"][0], "transmit_contact");
    assert_eq!(
        (d["value"].clone(), d["not_resolved"].clone()),
        (json!(1), json!(true))
    );
    assert!(!t.to_string().contains("Unlisted One"));
}

#[test]
fn shared_output_does_not_depend_on_the_new_fields_and_holds_none_of_them() {
    for file in ["dir_fields_basic.sample", "show_fields_basic.sample"] {
        let orig = read(file);
        let changed = with_records(file, |node, rec, _| {
            for f in field_specs(Some(LayoutId::FirstFamily), node)
                .iter()
                .skip(1)
            {
                for i in 0..f.width {
                    rec[f.offset + i] ^= if f.mask == 0 {
                        0xA5
                    } else {
                        (f.mask >> (8 * i)) as u8
                    };
                }
            }
        });
        assert_ne!(orig, changed);
        for o in [&DEFAULT, &REVEAL] {
            assert_eq!(
                render(&orig, Audience::Shared, o).unwrap(),
                render(&changed, Audience::Shared, o).unwrap(),
                "{file}"
            );
        }
        let text = render(&orig, Audience::Shared, &REVEAL)
            .unwrap()
            .to_string();
        let mut needles = vec![
            438_500_000u32.to_le_bytes().to_vec(),
            438_500_000u32.to_be_bytes().to_vec(),
        ];
        needles.push(b"438500000".to_vec());
        needles.push(b"0123456789012345".to_vec());
        for n in needles {
            for e in encodings(&n) {
                assert!(!text.contains(&e), "{file}");
            }
        }
    }
}

#[test]
fn every_new_sample_cut_at_many_lengths_and_with_single_bytes_flipped_gives_a_document_or_a_refusal(
) {
    for file in ["dir_fields_basic.sample", "dir_fields_unlisted.sample"] {
        let bytes = read(file);
        for cut in (0..bytes.len()).step_by(211) {
            for a in [Audience::Local, Audience::Shared] {
                let _ = render(&bytes[..cut], a, &REVEAL);
            }
        }
        for i in (0..bytes.len()).step_by(47) {
            for v in [0x01u8, 0xFF, 0x80] {
                let mut b = bytes.clone();
                b[i] ^= v;
                let _ = render(&b, Audience::Local, &REVEAL);
            }
        }
    }
}
