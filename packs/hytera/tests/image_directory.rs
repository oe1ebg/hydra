//! Tests of the image directory (capability image-directory). Every image is synthetic and comes from the generator
//! in `conformance/directory/`. No test opens a file outside the repository, a network or a device.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use hydra_pack::image::{
    read_directory, read_header, Directory, DirectoryError, Node, RecordClass, HEADER_LEN,
};

type Entry = BTreeMap<String, String>;

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/directory")
}

/// The MANIFEST has one flat JSON object of text values per line.
fn manifest() -> Vec<Entry> {
    let text = std::fs::read_to_string(dir().join("MANIFEST.json")).unwrap();
    text.lines()
        .filter(|l| l.starts_with('{'))
        .map(|l| {
            let parts: Vec<&str> = l.split('"').collect();
            let mut e = Entry::new();
            let mut i = 1;
            while i + 2 < parts.len() {
                e.insert(parts[i].to_owned(), parts[i + 2].to_owned());
                i += 4;
            }
            e
        })
        .collect()
}

fn read(name: &str) -> Vec<u8> {
    std::fs::read(dir().join(name)).unwrap()
}

fn images(m: &[Entry]) -> Vec<&Entry> {
    m.iter().filter(|e| e["type"] == "image").collect()
}

fn lines<'a>(m: &'a [Entry], file: &str, kind: &str) -> Vec<&'a Entry> {
    m.iter()
        .filter(|e| e["file"] == file && e["type"] == kind)
        .collect()
}

/// The directory borrows the image, so the image lives until the test process ends.
fn open(name: &str) -> Directory<'static> {
    read_directory(read(name).leak()).unwrap()
}

fn num<T: std::str::FromStr>(s: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    s.parse().unwrap()
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn node_of<'a>(d: &'a Directory<'a>, e: &Entry) -> &'a Node<'a> {
    &d.modules[num::<usize>(&e["module_index"])].nodes[num::<usize>(&e["node_index"])]
}

fn opt_num(s: &str) -> Option<u32> {
    (s != "-").then(|| num(s))
}

fn pairs(s: &str) -> Vec<(usize, usize)> {
    if s == "-" {
        return Vec::new();
    }
    s.split(',')
        .map(|p| {
            let (a, b) = p.split_once(':').unwrap();
            (num(a), num(b))
        })
        .collect()
}

fn list(s: &str) -> Vec<usize> {
    if s == "-" {
        return Vec::new();
    }
    s.split(',').map(num).collect()
}

fn findings_of(d: &Directory) -> Vec<(String, String, String)> {
    let mut v: Vec<_> = d
        .findings
        .iter()
        .map(|f| {
            (
                f.kind.name().to_owned(),
                f.module.map_or("-".into(), |m| m.to_string()),
                f.node.map_or("-".into(), |n| n.to_string()),
            )
        })
        .collect();
    v.sort();
    v
}

fn findings_in(m: &[Entry], file: &str) -> Vec<(String, String, String)> {
    let mut v: Vec<_> = lines(m, file, "finding")
        .iter()
        .map(|e| (e["kind"].clone(), e["module"].clone(), e["node"].clone()))
        .collect();
    v.sort();
    v
}

/// The images that open (status ok).
fn open_images(m: &[Entry]) -> Vec<&Entry> {
    images(m)
        .into_iter()
        .filter(|e| e["status"] == "ok")
        .collect()
}

fn check_node(d: &Directory, e: &Entry, bytes: &[u8]) {
    let n = node_of(d, e);
    assert_eq!(n.module_id, num::<u8>(&e["module_id"]), "{e:?}");
    assert_eq!(n.table_id, num::<u16>(&e["table_id"]), "{e:?}");
    assert_eq!(n.header_id, num::<u16>(&e["header_id"]), "{e:?}");
    assert_eq!(n.record_count, num::<u16>(&e["record_count"]), "{e:?}");
    assert_eq!(n.data_len, num::<u32>(&e["data_len"]), "{e:?}");
    assert_eq!(n.record_len, opt_num(&e["record_len"]), "{e:?}");
    assert_eq!(n.sub_nodes, e["sub_nodes"] == "1", "{e:?}");
    assert_eq!(n.live_count, num::<u16>(&e["live_count"]), "{e:?}");
    assert_eq!(n.position, num::<u64>(&e["position"]), "{e:?}");
    assert_eq!(n.data_position, num::<u64>(&e["data_position"]), "{e:?}");
    assert_eq!(format!("{:08x}", n.raw_06), e["raw_06"], "{e:?}");
    assert_eq!(format!("{:08x}", n.raw_0a), e["raw_0a"], "{e:?}");
    let at = |p: u64| &bytes[p as usize..p as usize + 4];
    assert_eq!(at(n.position + 6), n.raw_06.to_le_bytes());
    assert_eq!(at(n.position + 10), n.raw_0a.to_le_bytes());
    let live: Vec<(usize, usize)> = n.live.iter().map(|l| (l.logical, l.physical)).collect();
    assert_eq!(live, pairs(&e["live"]), "{e:?}");
    let of = |c| -> Vec<usize> {
        n.records
            .iter()
            .filter(|r| r.class == c)
            .map(|r| r.index)
            .collect()
    };
    assert_eq!(of(RecordClass::Stale), list(&e["stale"]), "{e:?}");
    assert_eq!(of(RecordClass::Unlisted), list(&e["unlisted"]), "{e:?}");
    assert_eq!(of(RecordClass::Empty), list(&e["empty"]), "{e:?}");
    assert_eq!(
        of(RecordClass::Live),
        live.iter().map(|l| l.1).collect::<Vec<_>>().tap_sorted(),
        "{e:?}"
    );
    assert_eq!(n.entry_slots_raw, unhex(&e["slots_raw"]), "{e:?}");
    // every record exactly once, with the bytes of the image
    let rl = n.record_len.unwrap_or(0) as u64;
    assert_eq!(n.records.len(), n.record_count as usize);
    for (i, r) in n.records.iter().enumerate() {
        assert_eq!(r.index, i);
        let p = (n.data_position + i as u64 * rl) as usize;
        assert_eq!(r.bytes, &bytes[p..p + rl as usize], "{e:?}");
    }
}

trait TapSorted {
    fn tap_sorted(self) -> Self;
}
impl TapSorted for Vec<usize> {
    fn tap_sorted(mut self) -> Self {
        self.sort();
        self
    }
}

fn check_image(m: &[Entry], e: &Entry) {
    let name = &e["file"];
    let bytes = read(name);
    let d = read_directory(&bytes).unwrap();
    assert_eq!(
        d.header.module_count,
        num::<u8>(&e["module_count"]),
        "{name}"
    );
    assert_eq!(d.header.raw_bit0, e["bit0"] == "1", "{name}");
    assert!(d.header.wide);
    assert_eq!(
        d.header.module_table_position,
        num::<u32>(&e["table_position"]),
        "{name}"
    );
    assert_eq!(findings_of(&d), findings_in(m, name), "{name}");
    let listed: Vec<usize> = d.modules.iter().map(|x| x.nodes.len()).collect();
    assert_eq!(listed, list(&e["listed"]), "{name}");
    for me in lines(m, name, "module") {
        let md = &d.modules[num::<usize>(&me["module_index"])];
        assert_eq!(md.id, num::<u8>(&me["id"]), "{name}");
        assert_eq!(md.position, num::<u64>(&me["position"]), "{name}");
        assert_eq!(md.node_count, num::<u16>(&me["node_count"]), "{name}");
        assert_eq!(md.node_data_len, num::<u32>(&me["node_data_len"]), "{name}");
        let p = md.position as usize;
        assert_eq!(
            md.raw_4_12.to_vec(),
            bytes[p + 4..p + 12].to_vec(),
            "{name}"
        );
    }
    for ne in lines(m, name, "node") {
        check_node(&d, ne, &bytes);
    }
}

#[test]
fn every_consistent_or_faulty_image_equals_its_manifest_entry() {
    let m = manifest();
    let list = open_images(&m);
    assert!(list.len() > 25);
    for e in list {
        check_image(&m, e);
    }
}

#[test]
fn consistent_images_give_no_finding() {
    let m = manifest();
    let mut n = 0;
    for e in open_images(&m) {
        if !e["file"].starts_with("dir_fault_") {
            assert!(open(&e["file"]).findings.is_empty(), "{}", e["file"]);
            n += 1;
        }
    }
    assert!(n >= 12);
}

#[test]
fn the_header_gives_the_manifest_values_and_the_raw_bit() {
    let m = manifest();
    let d = open("dir_bit0.sample");
    assert!(d.header.raw_bit0);
    assert!(!open("dir_basic.sample").header.raw_bit0);
    for e in open_images(&m) {
        let h = read_header(&read(&e["file"])).unwrap();
        assert_eq!(h.module_count, num::<u8>(&e["module_count"]));
    }
}

#[test]
fn the_narrow_format_is_not_supported_and_does_not_panic() {
    let err = read_directory(&read("dir_narrow.sample")).unwrap_err();
    assert!(matches!(err, DirectoryError::FormatNotSupported(ref h) if !h.wide));
    assert_eq!(err.reason(), "format_not_supported");
}

#[test]
fn no_magic_and_short_images_are_refused_with_their_own_reason() {
    let m = manifest();
    for e in images(&m) {
        if let Some(reason) = e["status"].strip_prefix("refuse:") {
            let err = read_directory(&read(&e["file"])).unwrap_err();
            assert_eq!(err.reason(), reason, "{}", e["file"]);
        }
    }
    assert_eq!(
        read_directory(&read("dir_no_magic.sample")).unwrap_err(),
        DirectoryError::NotAnImage
    );
    assert_eq!(
        read_directory(&read("dir_too_short.sample")).unwrap_err(),
        DirectoryError::TooShort
    );
    assert_eq!(read_directory(&[]).unwrap_err(), DirectoryError::TooShort);
    assert_eq!(HEADER_LEN, 0xC8);
}

#[test]
fn a_sub_node_flag_does_not_change_the_record_count() {
    let d = open("dir_sub_node.sample");
    let n = &d.modules[0].nodes[0];
    assert!(n.sub_nodes);
    assert_eq!(n.record_count, 2);
    assert_ne!(n.raw_dword0 >> 16, 2);
    assert!(!d.modules[0].nodes[1].sub_nodes);
}

#[test]
fn a_different_header_node_id_gives_both_ids_and_no_finding() {
    let d = open("dir_header_id.sample");
    let n = &d.modules[0].nodes[0];
    assert_eq!((n.table_id, n.header_id), (0x50, 0x51));
    assert!(d.findings.is_empty());
}

#[test]
fn the_record_length_comes_from_the_image_alone() {
    let a = open("dir_reclen_a.sample");
    let b = open("dir_reclen_b.sample");
    assert_eq!(
        a.modules[0].nodes[0].table_id,
        b.modules[0].nodes[0].table_id
    );
    assert_eq!(a.modules[0].nodes[0].record_len, Some(6));
    assert_eq!(b.modules[0].nodes[0].record_len, Some(22));
    // only the model code and the model string differ
    let (x, y) = (read("dir_model_a.sample"), read("dir_model_b.sample"));
    assert_ne!(x, y);
    assert_eq!(open("dir_model_a.sample"), open("dir_model_b.sample"));
    let diff: Vec<usize> = (0..x.len()).filter(|&i| x[i] != y[i]).collect();
    assert!(diff
        .iter()
        .all(|&i| (0x0B..0x1B).contains(&i) || (0x3C..0x58).contains(&i)));
}

#[test]
fn an_empty_node_has_no_records_and_no_finding() {
    let d = open("dir_empty_node.sample");
    let n = &d.modules[0].nodes[0];
    assert_eq!((n.record_count, n.data_len, n.record_len), (0, 0, None));
    assert!(n.records.is_empty() && n.live.is_empty());
    assert!(d.findings.is_empty());
}

/// The classes of the records of a node, in physical order.
fn classes(n: &Node) -> Vec<RecordClass> {
    n.records.iter().map(|r| r.class).collect()
}

#[test]
fn k_zero_gives_no_live_record_and_claims_nothing_about_content() {
    use RecordClass::{Empty, Unlisted};
    let bytes = read("dir_k0_records.sample");
    let d = read_directory(&bytes).unwrap();
    assert!(d.findings.is_empty());
    let nodes = &d.modules[0].nodes;
    assert_eq!(classes(&nodes[0]), vec![Empty; 3]);
    assert_eq!(classes(&nodes[1]), vec![Unlisted; 3]);
    assert_eq!(classes(&nodes[2]), vec![Empty, Unlisted, Empty, Empty]);
    // the last node has bad entries in its table: they are not checked
    assert_eq!(classes(&nodes[3]), vec![Unlisted, Empty, Unlisted]);
    for n in nodes {
        assert_eq!(n.live_count, 0);
        assert!(n.live.is_empty() && n.resolve_logical(1).is_none());
        // the table follows the record data and has a slot for each record
        let table = n.data_position as usize + n.data_len as usize;
        let len = 6 * n.record_count as usize;
        assert_eq!(n.entry_slots_raw, &bytes[table..table + len]);
    }
}

#[test]
fn the_same_records_with_k_one_are_live_stale_and_empty() {
    use RecordClass::{Empty, Live, Stale, Unlisted};
    let (d0, d1) = (
        open("dir_k0_same_bytes.sample"),
        open("dir_k1_same_bytes.sample"),
    );
    let (k0, k1) = (&d0.modules[0].nodes[0], &d1.modules[0].nodes[0]);
    assert_eq!(k0.data, k1.data);
    assert_eq!(classes(k0), vec![Empty, Unlisted, Empty, Empty]);
    // the live record is blank and stays live
    assert_eq!(classes(k1), vec![Live, Stale, Empty, Empty]);
    assert_eq!(
        (k0.entry_slots_raw.len(), k1.entry_slots_raw.len()),
        (24, 18)
    );
}

#[test]
fn k_zero_with_the_table_outside_the_image_gives_a_finding() {
    let d = open("dir_fault_k0_entry_table_outside.sample");
    let f: Vec<_> = d.findings.iter().map(|f| (f.kind.name(), f.node)).collect();
    assert_eq!(f, vec![("entry_table_outside", Some(0x20))]);
    let n = &d.modules[0].nodes[0];
    assert_eq!(classes(n), vec![RecordClass::Unlisted; 3]);
    assert!(n.live.is_empty() && n.entry_slots_raw.is_empty());
    // a table that starts exactly at the image end has no byte inside the image
    let mut bytes = read("dir_k0_same_bytes.sample");
    let p = open("dir_k0_same_bytes.sample").modules[0].nodes[0].position as usize;
    for (inside, findings) in [(0, 1), (1, 0)] {
        let offset = (bytes.len() - p - inside) as u32;
        bytes[p + 18..p + 22].copy_from_slice(&offset.to_le_bytes());
        let d = read_directory(&bytes).unwrap();
        assert_eq!(d.findings.len(), findings);
        assert_eq!(d.modules[0].nodes[0].entry_slots_raw.len(), inside);
    }
}

#[test]
fn the_live_records_follow_the_entry_table_order() {
    let d = open("dir_live_order.sample");
    let n = &d.modules[0].nodes[0];
    let live: Vec<(usize, usize)> = n.live.iter().map(|l| (l.logical, l.physical)).collect();
    assert_eq!(live, vec![(1, 3), (2, 2), (3, 1), (4, 0)]);
}

#[test]
fn arbitrary_entry_slots_after_k_give_no_finding_and_are_kept() {
    let bytes = read("dir_slots_junk.sample");
    let d = read_directory(&bytes).unwrap();
    assert!(d.findings.is_empty());
    let n = &d.modules[0].nodes[0];
    assert_eq!(n.live.len(), 2);
    assert_eq!(n.entry_slots_raw.len(), 18);
    let p = (n.position + 22 + u64::from(n.data_len) + 12) as usize;
    assert_eq!(n.entry_slots_raw, &bytes[p..p + 18]);
}

#[test]
fn nodes_in_table_order_need_not_follow_the_address_order() {
    let d = open("dir_out_of_order.sample");
    let ids: Vec<u16> = d.modules[0].nodes.iter().map(|n| n.table_id).collect();
    assert_eq!(ids, vec![0xA0, 0xA1, 0xA2]);
    let pos: Vec<u64> = d.modules[0].nodes.iter().map(|n| n.position).collect();
    assert!(pos[2] < pos[0] && pos[0] < pos[1]);
    assert!(d.findings.is_empty());
}

#[test]
fn the_same_node_id_in_two_modules_gives_no_finding() {
    let d = open("dir_same_id_two_modules.sample");
    assert!(d.findings.is_empty());
    assert_eq!(
        d.modules[0].nodes[0].table_id,
        d.modules[1].nodes[0].table_id
    );
    assert_ne!(
        d.modules[0].nodes[0].record_len,
        d.modules[1].nodes[0].record_len
    );
}

#[test]
fn stale_and_empty_records_are_kept_and_cover_every_slot_once() {
    let d = open("dir_basic.sample");
    let n = &d.modules[0].nodes[1];
    let class: Vec<RecordClass> = n.records.iter().map(|r| r.class).collect();
    assert_eq!(
        class,
        vec![
            RecordClass::Live,
            RecordClass::Empty,
            RecordClass::Empty,
            RecordClass::Live,
            RecordClass::Live
        ]
    );
    let n = &d.modules[1].nodes[1];
    assert_eq!(n.records[0].class, RecordClass::Empty);
    assert_eq!(n.records[3].class, RecordClass::Empty);
    assert_eq!(n.records[1].class, RecordClass::Stale);
}

#[test]
fn positions_resolve_and_out_of_range_gives_none() {
    let d = open("dir_basic.sample");
    let n = &d.modules[0].nodes[1];
    assert_eq!(n.resolve_logical(1), Some(3));
    assert_eq!(n.resolve_logical(2), Some(0));
    assert_eq!(n.resolve_logical(3), Some(4));
    assert_eq!(n.resolve_logical(0), None);
    assert_eq!(n.resolve_logical(4), None);
    for s in 1..=5 {
        assert_eq!(n.resolve_physical(s).unwrap().index, s - 1);
    }
    assert!(n.resolve_physical(0).is_none() && n.resolve_physical(6).is_none());
    let k0 = &d.modules[0].nodes[0];
    assert_eq!(k0.live_count, 0);
    assert_eq!(k0.resolve_logical(1), None);
    assert_eq!(k0.resolve_physical(4).unwrap().index, 3);
    assert_eq!(k0.resolve_logical(usize::MAX), None);
}

#[test]
fn each_fault_image_gives_the_findings_of_its_manifest_entry() {
    let m = manifest();
    let faults: Vec<&Entry> = open_images(&m)
        .into_iter()
        .filter(|e| e["file"].starts_with("dir_fault_"))
        .collect();
    assert_eq!(faults.len(), 23);
    let mut kinds: Vec<String> = faults
        .iter()
        .map(|e| findings_in(&m, &e["file"])[0].0.clone())
        .collect();
    kinds.sort();
    kinds.dedup();
    assert_eq!(kinds.len(), 18);
    for e in faults {
        let d = open(&e["file"]);
        assert_eq!(
            findings_of(&d),
            findings_in(&m, &e["file"]),
            "{}",
            e["file"]
        );
    }
}

#[test]
fn a_cut_node_gives_its_whole_records_and_every_byte_inside_the_image() {
    let bytes = read("dir_fault_node_data_outside.sample");
    let d = read_directory(&bytes).unwrap();
    let n = &d.modules[1].nodes[1];
    assert_eq!((n.record_count, n.data_len), (3, 60));
    assert_eq!(n.record_len, Some(20));
    let start = n.data_position as usize;
    // the third record is cut, so it is not given as a record
    assert_eq!(n.records.len(), 2);
    for (i, r) in n.records.iter().enumerate() {
        assert_eq!(r.index, i);
        assert_eq!(r.bytes, &bytes[start + 20 * i..start + 20 * i + 20]);
    }
    assert_eq!(n.records[1].class, RecordClass::Live);
    assert!(n.resolve_physical(3).is_none());
}

#[test]
fn the_raw_data_of_a_faulty_node_is_kept() {
    for (file, module, node, len) in [
        ("dir_fault_node_data_outside.sample", 1, 1, 52),
        ("dir_fault_length_not_divisible.sample", 1, 0, 13),
        ("dir_fault_zero_count_with_data.sample", 1, 0, 12),
    ] {
        let bytes = read(file);
        let d = read_directory(&bytes).unwrap();
        let n = &d.modules[module].nodes[node];
        let start = n.data_position as usize;
        assert_eq!(n.data, &bytes[start..start + len], "{file}");
    }
}

#[test]
fn nodes_past_the_record_limit_give_a_finding_and_no_records() {
    for file in [
        "dir_fault_record_limit_empty.sample",
        "dir_fault_record_limit_overlap.sample",
    ] {
        let bytes = read(file);
        let d = read_directory(&bytes).unwrap();
        let mut total = 0;
        for n in &d.modules[0].nodes {
            let over = d.findings.iter().any(|f| f.node == Some(n.table_id));
            let want = if over { 0 } else { n.record_count as usize };
            assert_eq!(n.records.len(), want, "{file}");
            assert!(n.record_len.is_some());
            total += n
                .records
                .iter()
                .map(|r| r.bytes.len().max(1))
                .sum::<usize>();
        }
        assert!(total <= 65536 + 2 * bytes.len(), "{file}");
    }
}

#[test]
fn an_empty_node_with_a_live_count_gives_a_finding() {
    let d = open("dir_fault_empty_node_live_count.sample");
    let n = &d.modules[0].nodes[0];
    assert_eq!((n.record_count, n.data_len, n.live_count), (0, 0, 5));
    let f: Vec<_> = d.findings.iter().map(|f| (f.kind.name(), f.node)).collect();
    assert_eq!(f, vec![("live_count_exceeds_records", Some(0x60))]);
}

#[test]
fn a_bad_entry_does_not_move_the_positions_after_it() {
    let d = open("dir_fault_entry_index_range.sample");
    let n = &d.modules[0].nodes[1];
    assert_eq!(n.live_count, 2);
    assert_eq!(n.resolve_logical(1), None);
    assert_eq!(n.resolve_logical(2), Some(0));
    let d = open("dir_fault_entry_index_duplicate.sample");
    let n = &d.modules[0].nodes[1];
    assert_eq!(n.resolve_logical(1), Some(2));
    assert_eq!(n.resolve_logical(2), None);
}

#[test]
fn bits_without_a_name_do_not_change_a_field_and_are_kept() {
    let bytes = read("dir_unnamed_bits.sample");
    let d = read_directory(&bytes).unwrap();
    let m = &d.modules[0];
    assert_eq!((m.node_count, m.raw_dword0 >> 27), (2, 0x1F));
    let n = &m.nodes[0];
    assert_eq!((n.header_id, n.record_count, n.live_count), (0xC0, 3, 2));
    assert!(!n.sub_nodes);
    let p = n.position as usize;
    assert_eq!(n.raw_dword0.to_le_bytes(), bytes[p..p + 4]);
    assert_eq!(n.raw_04.to_le_bytes(), bytes[p + 4..p + 8]);
}

#[test]
fn the_spec_names_each_refusal_reason_and_finding_kind() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec =
        std::fs::read_to_string(root.join("openspec/specs/image-directory/spec.md")).unwrap();
    let m = manifest();
    let reasons = m
        .iter()
        .filter(|e| e["type"] == "image")
        .filter_map(|e| e["status"].strip_prefix("refuse:"));
    let kinds = m
        .iter()
        .filter(|e| e["type"] == "finding")
        .map(|e| e["kind"].as_str());
    for name in reasons.chain(kinds) {
        assert!(spec.contains(&format!("`{name}`")), "{name}");
    }
}

#[test]
fn truncations_and_byte_flips_never_panic() {
    let m = manifest();
    for e in images(&m) {
        let bytes = read(&e["file"]);
        for cut in (0..bytes.len()).step_by(7) {
            let _ = read_directory(&bytes[..cut]);
        }
        for i in (0..bytes.len()).step_by(3) {
            for v in [0x00u8, 0xFF, 0x80] {
                let mut b = bytes.clone();
                b[i] ^= v;
                let _ = read_directory(&b);
            }
        }
    }
}

#[test]
fn the_directory_module_does_no_io() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/image");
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
            assert!(!text.contains(banned), "{banned}");
        }
    }
}

#[test]
fn the_generated_images_are_synthetic() {
    let m = manifest();
    for e in images(&m) {
        let b = read(&e["file"]);
        assert_eq!(hydra_sha(&b), e["sha256"], "{}", e["file"]);
        if b.len() >= 0x58 {
            let text = String::from_utf8_lossy(&b[0x0B..0x1B]).into_owned();
            assert!(text.starts_with("SYN-"), "{text}");
        }
    }
}

/// A small SHA-256, so the test needs no dependency.
fn hydra_sha(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}
