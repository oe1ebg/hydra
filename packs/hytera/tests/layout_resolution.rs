//! Tests of the layout of an image (capability layout-resolution). Every image is synthetic and comes from the
//! generator in `conformance/directory/`. No test opens a file outside the repository, a network or a device.

#[path = "data/common.rs"]
mod common;

use common::*;
use hydra_pack::image::{read_directory, DirectoryError};
use hydra_pack::layout::{
    declared_fields, decode_record, resolve, DecodedRecord, FieldDecl, LayoutFindingKind, LayoutId,
    Status, DECLARATIONS, FORMAT_KEY, SOURCE,
};

fn layout_of(name: &str) -> hydra_pack::layout::Resolution {
    let bytes = read(name);
    resolve(&read_directory(&bytes).unwrap())
}

const ROW_IMAGES: [(&str, LayoutId); 4] = [
    ("dir_layout_first.sample", LayoutId::FirstFamily),
    ("dir_layout_older.sample", LayoutId::OlderFamily),
    ("dir_layout_variant_a.sample", LayoutId::OlderVariantA),
    ("dir_layout_variant_b.sample", LayoutId::OlderVariantB),
];

#[test]
fn the_four_layouts_are_declared_with_their_lengths_and_status() {
    let table = [
        (
            LayoutId::FirstFamily,
            [120, 100, 160, 40, 3598],
            704,
            Status::Confirmed,
        ),
        (
            LayoutId::OlderFamily,
            [96, 100, 48, 40, 3598],
            42,
            Status::Confirmed,
        ),
        (
            LayoutId::OlderVariantA,
            [80, 76, 48, 40, 3598],
            42,
            Status::Unconfirmed,
        ),
        (
            LayoutId::OlderVariantB,
            [84, 76, 48, 40, 3598],
            42,
            Status::Unconfirmed,
        ),
    ];
    assert_eq!(DECLARATIONS.len(), 4);
    for (id, [n38, n39, contacts, n36, n35], node, status) in table {
        let d = DECLARATIONS.iter().find(|d| d.id == id).unwrap();
        assert_eq!(
            (d.node_38, d.node_39, d.contacts_len, d.node_36, d.node_35),
            (n38, n39, contacts, n36, n35)
        );
        assert_eq!(d.contacts_node, node);
        assert_eq!(d.status, status);
    }
    assert_eq!(SOURCE, "analysis of vendor files");
}

#[test]
fn the_kit_declarations_equal_the_code_table() {
    let spec = hydra_pack::spec();
    let format = spec.format(FORMAT_KEY).expect("the format is declared");
    let names: Vec<&str> = format.layouts.iter().map(|l| l.name.as_str()).collect();
    let expect: Vec<&str> = DECLARATIONS.iter().map(|d| d.id.name()).collect();
    assert_eq!(names, expect);
    for d in &DECLARATIONS {
        let entry = &format.params["layout_decision"][d.id.name()];
        let lens = &entry["record_lengths"];
        for (node, len) in d.deciding() {
            assert_eq!(
                lens[node.to_string()].as_u64(),
                Some(u64::from(len)),
                "{node}"
            );
        }
        assert_eq!(lens.as_object().unwrap().len(), 5);
        let evidence = match d.status {
            Status::Confirmed => "C",
            Status::Unconfirmed => "E",
        };
        assert_eq!(entry["evidence"], evidence);
        assert_eq!(entry["source"][0], "vendor-file");
    }
}

#[test]
fn each_row_image_gives_its_layout() {
    for (file, id) in ROW_IMAGES {
        let r = layout_of(file);
        assert_eq!(r.layout, Some(id), "{file}");
    }
}

#[test]
fn every_image_gives_the_layout_of_its_manifest_entry() {
    let m = manifest();
    let images = layout_images(&m);
    assert!(images.len() >= 19);
    for file in images {
        let want = lines(&m, &file, "layout")[0];
        let r = layout_of(&file);
        assert_eq!(r.name(), want["layout"], "{file}");
        let kinds: Vec<&str> = r.findings.iter().map(|f| f.kind.name()).collect();
        let expect: Vec<&str> = if want["finding"] == "-" {
            vec![]
        } else {
            vec![want["finding"].as_str()]
        };
        assert_eq!(kinds, expect, "{file}");
    }
}

#[test]
fn a_mixture_gives_not_known_and_no_refusal() {
    let m = manifest();
    let mixtures: Vec<String> = layout_images(&m)
        .into_iter()
        .filter(|f| f.starts_with("dir_layout_unknown_"))
        .collect();
    assert_eq!(mixtures.len(), 8);
    for file in mixtures {
        let bytes = read(&file);
        let dir = read_directory(&bytes).expect("no refusal");
        assert!(dir.findings.is_empty(), "{file}");
        let r = resolve(&dir);
        assert_eq!(r.layout, None, "{file}");
        assert_eq!(r.findings.len(), 1, "{file}");
        assert_eq!(r.findings[0].kind, LayoutFindingKind::LayoutNotKnown);
        assert_eq!(r.findings[0].to_string(), "layout_not_known");
        // the listing of the directory does not change
        let listed: Vec<usize> = dir.modules.iter().map(|x| x.nodes.len()).collect();
        let want: Vec<usize> = lines(&m, &file, "image")[0]["listed"]
            .split(',')
            .map(|x| x.parse().unwrap())
            .collect();
        assert_eq!(listed, want, "{file}");
        assert_eq!(
            dir.modules.iter().flat_map(|x| &x.nodes).count(),
            lines(&m, &file, "node").len(),
            "{file}"
        );
    }
}

#[test]
fn known_layouts_give_no_layout_not_known() {
    for (file, id) in ROW_IMAGES {
        let r = layout_of(file);
        assert!(r
            .findings
            .iter()
            .all(|f| f.kind != LayoutFindingKind::LayoutNotKnown));
        assert_eq!(r.layout, Some(id));
    }
}

#[test]
fn a_variant_gives_one_finding_with_its_name_family_and_status() {
    for (file, name) in [
        ("dir_layout_variant_a.sample", "older_variant_a"),
        ("dir_layout_variant_b.sample", "older_variant_b"),
    ] {
        let r = layout_of(file);
        assert_eq!(r.findings.len(), 1);
        let f = r.findings[0];
        assert_eq!(f.kind, LayoutFindingKind::LayoutVariant);
        assert_eq!(f.layout.unwrap().name(), name);
        assert_eq!(f.layout.unwrap().family(), "older family");
        assert_eq!(
            f.to_string(),
            format!("layout_variant: {name} of the older family, unconfirmed")
        );
        // the finding holds the name and the status, and no record bytes
        let bytes = read(file);
        let text = format!("{f} {f:?}");
        for w in bytes.windows(6).step_by(5) {
            assert!(!text.contains(&hex(w)));
        }
    }
    for file in ["dir_layout_first.sample", "dir_layout_older.sample"] {
        assert!(layout_of(file).findings.is_empty(), "{file}");
    }
}

#[test]
fn model_size_and_record_counts_do_not_change_the_layout() {
    for (a, b) in [
        ("dir_layout_first.sample", "dir_layout_first_alt.sample"),
        ("dir_layout_older.sample", "dir_layout_older_alt.sample"),
    ] {
        let (x, y) = (read(a), read(b));
        assert_ne!(x.len(), y.len());
        assert_ne!(&x[0x0B..0x1B], &y[0x0B..0x1B], "the model code differs");
        assert_ne!(&x[0x3C..0x58], &y[0x3C..0x58], "the model string differs");
        let (dx, dy) = (read_directory(&x).unwrap(), read_directory(&y).unwrap());
        let counts = |d: &hydra_pack::image::Directory| -> Vec<u16> {
            d.modules[0].nodes.iter().map(|n| n.record_count).collect()
        };
        assert_ne!(counts(&dx), counts(&dy));
        assert_eq!(resolve(&dx), resolve(&dy));
        assert!(resolve(&dx).layout.is_some());
    }
}

#[test]
fn a_directory_finding_does_not_stop_the_decision() {
    let bytes = read("dir_fault_layout_with_finding.sample");
    let dir = read_directory(&bytes).unwrap();
    assert_eq!(dir.findings.len(), 1);
    assert_eq!(resolve(&dir).layout, Some(LayoutId::FirstFamily));
}

#[test]
fn a_deciding_node_without_a_record_length_counts_as_absent() {
    let bytes = read("dir_layout_unknown_no_length.sample");
    let dir = read_directory(&bytes).unwrap();
    let n38 = &dir.modules[0].nodes[0];
    assert_eq!((n38.table_id, n38.record_len), (38, None));
    assert_eq!(resolve(&dir).layout, None);
}

#[test]
fn a_contacts_node_without_records_beside_the_other_one_gives_not_known() {
    for (file, empty) in [
        ("dir_layout_unknown_empty_42.sample", 42),
        ("dir_layout_unknown_empty_704.sample", 704),
    ] {
        let bytes = read(file);
        let dir = read_directory(&bytes).unwrap();
        let n = dir.modules[0]
            .nodes
            .iter()
            .find(|n| n.table_id == empty)
            .unwrap();
        assert_eq!((n.record_count, n.record_len), (0, None));
        assert_eq!(resolve(&dir).layout, None, "{file}");
    }
}

fn sample() -> Vec<u8> {
    (0..96u32).map(|i| (i * 7 + 3) as u8).collect()
}

const FIELDS: [FieldDecl; 3] = [
    FieldDecl {
        name: "a",
        offset: 0,
        len: 8,
    },
    FieldDecl {
        name: "b",
        offset: 64,
        len: 8,
    },
    FieldDecl {
        name: "c",
        offset: 76,
        len: 8,
    },
];

#[test]
fn a_field_across_the_record_end_is_absent_and_the_others_keep_their_offsets() {
    let full = sample();
    let short = &full[..80];
    let d: DecodedRecord = decode_record(&FIELDS, short);
    assert_eq!(d.fields[0].value, Some(&full[0..8]));
    assert_eq!(d.fields[1].value, Some(&full[64..72]));
    assert_eq!(
        d.fields[2].value, None,
        "the field that does not fit is absent"
    );
    let whole = decode_record(&FIELDS, &full);
    assert_eq!(whole.fields[2].value, Some(&full[76..84]));
    // the fields that fit are at the same offsets in the short and in the full record
    for i in 0..2 {
        assert_eq!(d.fields[i], whole.fields[i]);
    }
    // the bytes of an absent field are unknown bytes
    assert!(d
        .unknown
        .iter()
        .any(|s| s.offset <= 76 && s.offset + s.len >= 80));
}

#[test]
fn a_field_of_zero_bytes_and_an_absent_field_are_told_apart() {
    let zeros = [0u8; 80];
    let d = decode_record(&FIELDS, &zeros);
    assert_eq!(d.fields[0].value, Some(&zeros[..8]));
    assert_eq!(d.fields[2].value, None);
    assert_ne!(d.fields[0].value, d.fields[2].value);
}

#[test]
fn declared_fields_and_unknown_bytes_give_back_every_record() {
    let m = manifest();
    let mut records = 0;
    for file in layout_images(&m) {
        let bytes = read(&file);
        let dir = read_directory(&bytes).unwrap();
        let layout = resolve(&dir).layout;
        for n in dir.modules.iter().flat_map(|x| &x.nodes) {
            for r in &n.records {
                let len = r.bytes.len();
                // the fields of the pack (none yet) and a synthetic declaration that crosses the end
                let own = declared_fields(layout, n.table_id);
                let synthetic = [
                    FieldDecl {
                        name: "x",
                        offset: 1,
                        len: 5,
                    },
                    FieldDecl {
                        name: "y",
                        offset: len / 2,
                        len: 4,
                    },
                    FieldDecl {
                        name: "z",
                        offset: len.saturating_sub(3),
                        len: 6,
                    },
                ];
                for fields in [own, &synthetic[..]] {
                    let d = decode_record(fields, r.bytes);
                    let mut back = vec![None; len];
                    for f in d
                        .fields
                        .iter()
                        .filter_map(|f| f.value.map(|v| (f.offset, v)))
                    {
                        for (i, b) in f.1.iter().enumerate() {
                            assert!(back[f.0 + i].replace(*b).is_none(), "overlap");
                        }
                    }
                    for s in &d.unknown {
                        for i in s.offset..s.offset + s.len {
                            assert!(back[i].replace(r.bytes[i]).is_none(), "overlap");
                        }
                    }
                    assert_eq!(
                        back.into_iter().map(Option::unwrap).collect::<Vec<_>>(),
                        r.bytes
                    );
                    if fields.is_empty() {
                        assert_eq!(d.unknown.len(), 1);
                        assert_eq!((d.unknown[0].offset, d.unknown[0].len), (0, len));
                    }
                }
                records += 1;
            }
        }
    }
    assert!(records > 100);
}

#[test]
fn layout_resolution_never_panics_and_does_no_io() {
    let m = manifest();
    for file in layout_images(&m) {
        let bytes = read(&file);
        for cut in (0..bytes.len()).step_by(11) {
            if let Ok(d) = read_directory(&bytes[..cut]) {
                let _ = resolve(&d);
            }
        }
        for i in (0..bytes.len()).step_by(5) {
            for v in [0x01u8, 0xFF, 0x80] {
                let mut b = bytes.clone();
                b[i] ^= v;
                match read_directory(&b) {
                    Ok(d) => {
                        let _ = resolve(&d);
                    }
                    Err(e) => assert!(matches!(
                        e,
                        DirectoryError::TooShort
                            | DirectoryError::NotAnImage
                            | DirectoryError::FormatNotSupported(_)
                    )),
                }
            }
        }
    }
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/layout");
    for entry in std::fs::read_dir(src).unwrap() {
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
