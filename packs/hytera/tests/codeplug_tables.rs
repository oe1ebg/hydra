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
use hydra_pack::secret::render::{render, render_buffer, Audience, Options};
use hydra_pack::tables;
use serde_json::{json, Value};

const REVEAL: Options = Options {
    reveal_hidden: true,
    hide_unknown_content: false,
};
const DEFAULT: Options = Options {
    reveal_hidden: false,
    hide_unknown_content: false,
};

const TABLE_IMAGES: [&str; 5] = [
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
    assert_eq!(fields.len(), 12);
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
        assert_eq!(d.ty, f.ty.kit_type(), "{key}");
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
        assert_eq!(raw["source"], json!(["vendor-file"]), "{key}");
    }
    assert_eq!(spec.fields.len(), fields.len());
    for node in [38, 39, 704, 36, 35] {
        assert!(spec.record(&record_key(node)).is_some(), "{node}");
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
                let mut back = vec![None; r.bytes.len()];
                for f in d
                    .fields
                    .iter()
                    .filter_map(|f| f.value.map(|v| (f.offset, v)))
                {
                    for (i, b) in f.1.iter().enumerate() {
                        assert!(back[f.0 + i].replace(*b).is_none());
                    }
                }
                for s in &d.unknown {
                    for i in s.offset..s.offset + s.len {
                        assert!(back[i].replace(r.bytes[i]).is_none());
                    }
                }
                let whole: Vec<u8> = back.into_iter().map(Option::unwrap).collect();
                assert_eq!(whole, r.bytes);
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
    for (id, len, fields) in nodes {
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
                let want = declared.then_some(b[start + i]);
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
