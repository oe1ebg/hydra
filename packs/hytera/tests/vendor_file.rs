//! Tests of the vendor files (capability vendor-file). Every file is synthetic and comes from the generator in
//! `conformance/`. No test opens a file outside the repository, a network or a device.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use hydra_pack::file::{
    build, build_with_image, build_with_key, detect_kind, parse, parse_with_key, Aes, Damage,
    FileError, Finding, Kind, VendorFile, VendorFileFormat, BODY_ROUNDS, FIXED_KEY, MARKER,
};
use hydra_pack::kit::Format;

type Entry = BTreeMap<String, String>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn conformance() -> PathBuf {
    root().join("conformance")
}

/// The MANIFEST has one flat JSON object of text values per line.
fn manifest() -> Vec<Entry> {
    let text = std::fs::read_to_string(conformance().join("MANIFEST.json")).unwrap();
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
    std::fs::read(conformance().join(name)).unwrap()
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn key_of(e: &Entry) -> [u8; 16] {
    if e["opens_with"] == "constant" {
        return FIXED_KEY;
    }
    match e["key"].as_str() {
        "-" => FIXED_KEY,
        k => unhex(k).try_into().unwrap(),
    }
}

fn open(e: &Entry) -> Result<VendorFile, FileError> {
    parse_with_key(&read(&e["file"]), &key_of(e))
}

fn with_kind<'a>(m: &'a [Entry], kinds: &'a [&str]) -> impl Iterator<Item = &'a Entry> {
    m.iter()
        .filter(move |e| kinds.contains(&e["kind"].as_str()))
}

fn ok_entries(m: &[Entry]) -> Vec<&Entry> {
    m.iter().filter(|e| e["expect"] == "ok").collect()
}

fn text_or_dash(v: &Option<String>) -> String {
    v.clone().unwrap_or_else(|| "-".into())
}

#[test]
fn the_manifest_lists_exactly_the_files_of_the_directory() {
    let m = manifest();
    let mut listed: Vec<String> = m.iter().map(|e| e["file"].clone()).collect();
    listed.sort();
    let mut present: Vec<String> = std::fs::read_dir(conformance())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".sample") || n.ends_with(".rcdx"))
        .collect();
    present.sort();
    assert_eq!(listed, present);
    assert!(m.len() >= 20);
}

#[test]
fn each_valid_file_is_detected_as_its_kind() {
    let m = manifest();
    for e in m
        .iter()
        .filter(|e| matches!(e["kind"].as_str(), "bare" | "plain" | "protected"))
    {
        // the kind does not depend on the image variant check
        assert_eq!(
            detect_kind(&read(&e["file"])).unwrap().name(),
            e["kind"],
            "{}",
            e["file"]
        );
    }
}

#[test]
fn a_plain_body_is_not_decrypted() {
    let e = &manifest()
        .into_iter()
        .find(|e| e["file"] == "plain_valid.sample")
        .unwrap();
    let file = open(e).unwrap();
    assert_eq!(file.kind, Kind::Plain);
    assert_eq!(file.image, read(&e["image"]));
}

#[test]
fn the_container_fields_equal_the_manifest() {
    let m = manifest();
    for e in with_kind(&m, &["plain", "protected"]).filter(|e| e["expect"] == "ok") {
        let c = open(e).unwrap().container.unwrap();
        assert_eq!(c.version.to_string(), e["version"], "{}", e["file"]);
        assert_eq!(c.total_size.to_string(), e["total_size"], "{}", e["file"]);
        assert_eq!(c.section_a, unhex(&e["section_a"]), "{}", e["file"]);
        assert_eq!(c.section_b, unhex(&e["section_b"]), "{}", e["file"]);
        assert_eq!(c.body_length.to_string(), e["body_length"], "{}", e["file"]);
        assert_eq!(c.body_offset.to_string(), e["body_offset"], "{}", e["file"]);
    }
}

#[test]
fn the_images_equal_the_clear_images_and_the_header_values_equal_the_manifest() {
    let m = manifest();
    for e in ok_entries(&m) {
        let file = open(e).unwrap();
        let image_name = if e["image"] == "-" {
            &e["file"]
        } else {
            &e["image"]
        };
        assert_eq!(file.image, read(image_name), "{}", e["file"]);
        assert_eq!(
            text_or_dash(&file.header.model_code.text),
            e["model_code"],
            "{}",
            e["file"]
        );
        assert_eq!(
            text_or_dash(&file.header.model_string.text),
            e["model_string"],
            "{}",
            e["file"]
        );
        assert_eq!(
            text_or_dash(&file.header.firmware_version.text),
            e["firmware_version"],
            "{}",
            e["file"]
        );
        assert_eq!(
            text_or_dash(&file.header.display_name.text),
            e["display_name"],
            "{}",
            e["file"]
        );
    }
}

#[test]
fn a_short_image_loses_only_the_display_name() {
    let m = manifest();
    let e = m
        .iter()
        .find(|e| e["file"] == "bare_short_image.sample")
        .unwrap();
    let h = open(e).unwrap().header;
    assert!(h.display_name.text.is_none() && h.display_name.raw.is_empty());
    assert!(
        h.model_code.text.is_some()
            && h.model_string.text.is_some()
            && h.firmware_version.text.is_some()
    );
}

#[test]
fn a_non_ascii_model_code_opens_with_no_text() {
    let m = manifest();
    let e = m
        .iter()
        .find(|e| e["file"] == "bare_non_ascii_model.sample")
        .unwrap();
    let h = open(e).unwrap().header;
    assert!(h.model_code.text.is_none());
    assert_eq!(h.model_code.raw.len(), 16);
    assert!(h.model_string.text.is_some());
}

#[test]
fn the_findings_equal_the_manifest_and_every_byte_is_kept() {
    let m = manifest();
    for e in ok_entries(&m) {
        let file = open(e).unwrap();
        let names: Vec<&str> = file.findings.iter().map(Finding::name).collect();
        let expected = if e["findings"] == "-" {
            String::new()
        } else {
            e["findings"].clone()
        };
        assert_eq!(names.join(","), expected, "{}", e["file"]);
        assert_eq!(
            file.extra.len().to_string(),
            e["extra_len"],
            "{}",
            e["file"]
        );
    }
    let bytes = read("finding_extra_bytes.sample");
    let file = parse(&bytes).unwrap();
    assert_eq!(file.extra, bytes[bytes.len() - 9..]);
    assert_eq!(
        file.image.len(),
        file.container.as_ref().unwrap().body_length as usize
    );
}

#[test]
fn damage_and_other_refusals_give_the_reason_of_the_manifest() {
    let m = manifest();
    for e in m.iter().filter(|e| e["expect"] != "ok") {
        let reason = e["expect"].strip_prefix("refuse:").unwrap();
        let err = open(e).unwrap_err();
        assert_eq!(err.reason(), reason, "{}", e["file"]);
        let is_damage = matches!(err, FileError::Damaged(_));
        assert_eq!(is_damage, e["file"].starts_with("damage_"), "{}", e["file"]);
    }
}

#[test]
fn a_synthetic_key_file_does_not_decrypt_with_the_constant_and_is_no_damage() {
    let m = manifest();
    let e = m
        .iter()
        .find(|e| e["file"] == "protected_other_key.sample")
        .unwrap();
    let bytes = read(&e["file"]);
    assert!(VendorFileFormat
        .parse(VendorFileFormat.detect(&bytes).unwrap(), &bytes)
        .is_err());
    assert_eq!(parse(&bytes), Err(FileError::NotDecrypted));
    // with its own key it opens
    let own: [u8; 16] = unhex(&e["key"]).try_into().unwrap();
    assert!(parse_with_key(&bytes, &own).is_ok());
}

#[test]
fn variants_are_refused_for_each_kind() {
    for name in ["bare_variant.sample", "plain_variant.sample"] {
        assert_eq!(
            parse(&read(name)),
            Err(FileError::VariantNotKnown),
            "{name}"
        );
    }
    let m = manifest();
    let e = m
        .iter()
        .find(|e| e["file"] == "protected_variant.sample")
        .unwrap();
    assert_eq!(open(e), Err(FileError::VariantNotKnown));
}

#[test]
fn unknown_empty_and_short_buffers_are_refused_without_a_panic() {
    assert_eq!(
        parse(&read("unknown_file.sample")),
        Err(FileError::KindNotKnown)
    );
    assert_eq!(parse(&[]), Err(FileError::KindNotKnown));
    assert_eq!(parse(&MARKER[..10]), Err(FileError::KindNotKnown));
    assert_eq!(
        parse(&[0x16, 0x01, b'R', b'C', b'D']),
        Err(FileError::KindNotKnown)
    );
    // the format refuses with an error too
    let f = VendorFileFormat;
    assert!(f.detect(&read("unknown_file.sample")).is_none());
}

#[test]
fn parse_then_build_gives_the_file_again() {
    let m = manifest();
    for e in ok_entries(&m) {
        let bytes = read(&e["file"]);
        let key = key_of(e);
        let file = parse_with_key(&bytes, &key).unwrap();
        assert_eq!(build_with_key(&file, &key).unwrap(), bytes, "{}", e["file"]);
    }
}

#[test]
fn a_changed_image_length_updates_the_body_length_and_the_total_size_only() {
    let m = manifest();
    for name in [
        "plain_valid.sample",
        "protected_valid.sample",
        "finding_total_size.sample",
    ] {
        let e = m.iter().find(|e| e["file"] == name).unwrap();
        let key = key_of(e);
        let bytes = read(name);
        let file = parse_with_key(&bytes, &key).unwrap();
        let c = file.container.clone().unwrap();
        for new_len in [file.image.len() + 21, file.image.len() - 37] {
            let mut image = file.image.clone();
            image.resize(new_len, 0x5A);
            let out = build_with_image(&file, &image, &key).unwrap();
            let delta = new_len as i64 - file.image.len() as i64;
            let mut expected = bytes[..c.body_offset].to_vec();
            expected[0x18..0x1C]
                .copy_from_slice(&((i64::from(c.total_size) + delta) as u32).to_le_bytes());
            expected[c.body_offset - 4..].copy_from_slice(&(new_len as u32).to_le_bytes());
            assert_eq!(&out[..c.body_offset], &expected[..], "{name}");
            let again = parse_with_key(&out, &key).unwrap();
            assert_eq!(again.image, image, "{name}");
        }
    }
}

#[test]
fn a_changed_image_length_keeps_the_extra_bytes() {
    let bytes = read("finding_extra_bytes.sample");
    let file = parse(&bytes).unwrap();
    assert_eq!(file.extra.len(), 9);
    for new_len in [file.image.len() + 21, file.image.len() - 37] {
        let mut image = file.image.clone();
        image.resize(new_len, 0x5A);
        let out = build_with_image(&file, &image, &FIXED_KEY).unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(again.image, image);
        assert_eq!(again.extra, file.extra);
    }
}

#[test]
fn a_total_size_too_small_for_a_shorter_image_has_its_own_reason() {
    let mut bytes = read("plain_valid.sample");
    bytes[0x18..0x1C].copy_from_slice(&10u32.to_le_bytes());
    let file = parse(&bytes).unwrap();
    let shorter = |by: usize| {
        let image = &file.image[..file.image.len() - by];
        build_with_image(&file, image, &FIXED_KEY)
    };
    // the field can go down to 0, but not below it
    assert_eq!(shorter(10).unwrap()[0x18..0x1C], [0; 4]);
    let err = shorter(11).unwrap_err();
    assert_eq!(err, FileError::TotalSizeTooSmall);
    assert_eq!(err.reason(), "total_size_too_small");
    // a field that would pass the 32-bit limit is still too large
    bytes[0x18..0x1C].copy_from_slice(&u32::MAX.to_le_bytes());
    let file = parse(&bytes).unwrap();
    let mut image = file.image.clone();
    image.push(0);
    assert_eq!(
        build_with_image(&file, &image, &FIXED_KEY),
        Err(FileError::TooLarge)
    );
}

#[test]
fn a_bare_image_builds_as_itself() {
    let bytes = read("bare_valid.sample");
    assert_eq!(build(&parse(&bytes).unwrap()).unwrap(), bytes);
}

#[test]
fn the_format_round_trips_a_container_made_with_the_constant() {
    let image = read("bare_odd_length.sample");
    let body = Aes::new(&FIXED_KEY, BODY_ROUNDS)
        .unwrap()
        .encrypt_body(&image);
    let mut file = read("protected_odd_length.sample");
    let off = parse_with_key(
        &file,
        &unhex_key(&manifest(), "protected_odd_length.sample"),
    )
    .unwrap()
    .container
    .unwrap()
    .body_offset;
    file.truncate(off);
    file.extend_from_slice(&body);
    let f = VendorFileFormat;
    let detected = f.detect(&file).unwrap();
    assert_eq!(detected.layout, "protected");
    let parsed = f.parse(detected, &file).unwrap();
    assert_eq!(f.build(&parsed).unwrap(), file);
    assert_eq!(parse(&file).unwrap().image, image);
}

fn unhex_key(m: &[Entry], name: &str) -> [u8; 16] {
    key_of(m.iter().find(|e| e["file"] == name).unwrap())
}

#[test]
fn the_format_reports_findings_as_notes_and_refuses_damage() {
    let f = VendorFileFormat;
    assert_eq!(f.key(), "vendor_file");
    let bytes = read("finding_version.sample");
    let parsed = f.parse(f.detect(&bytes).unwrap(), &bytes).unwrap();
    assert_eq!(parsed.detected().notes.len(), 1);
    assert_eq!(parsed.detected().layout, "plain");
    let bad = read("damage_tag_a.sample");
    let d = f
        .detect(&bad)
        .expect("a damaged container is still of the format");
    assert_eq!(d.layout, "container");
    assert!(f.parse(d, &bad).is_err());
}

#[test]
fn truncations_and_byte_flips_never_panic() {
    let m = manifest();
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for e in m.iter() {
        let bytes = read(&e["file"]);
        let key = key_of(e);
        for _ in 0..200 {
            let cut = (next() as usize) % (bytes.len() + 1);
            let _ = parse_with_key(&bytes[..cut], &key);
            let mut flipped = bytes.clone();
            for _ in 0..3 {
                let at = (next() as usize) % flipped.len();
                flipped[at] ^= 1 << (next() % 8);
            }
            if let Ok(file) = parse_with_key(&flipped, &key) {
                let _ = build_with_key(&file, &key);
            }
            let _ = detect_kind(&flipped);
        }
    }
    // a length field that points far past the end
    let mut huge = read("plain_valid.sample");
    huge[0x20..0x24].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(
        parse(&huge),
        Err(FileError::Damaged(Damage::SectionTooShort))
    );
}

#[test]
fn the_cipher_gives_the_published_vector_and_inverts_with_four_rounds() {
    let key: [u8; 16] = unhex("2b7e151628aed2a6abf7158809cf4f3c")
        .try_into()
        .unwrap();
    let plain: [u8; 16] = unhex("3243f6a8885a308d313198a2e0370734")
        .try_into()
        .unwrap();
    let cipher: [u8; 16] = unhex("3925841d02dc09fbdc118597196a0b32")
        .try_into()
        .unwrap();
    let aes = Aes::new(&key, 10).unwrap();
    assert_eq!(aes.encrypt_block(&plain), cipher);
    assert_eq!(aes.decrypt_block(&cipher), plain);
    let four = Aes::new(&key, BODY_ROUNDS).unwrap();
    assert_eq!(four.decrypt_block(&four.encrypt_block(&plain)), plain);
}

fn tracked_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if matches!(name.as_str(), "target" | ".git" | "node_modules" | ".local") {
            continue;
        }
        if path.is_dir() {
            tracked_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "wasm") {
            // the built wasm module of the page holds the compiled pack, and the build output is not tracked
        } else {
            out.push(path);
        }
    }
}

#[test]
fn the_key_value_is_in_one_file_only() {
    let mut files = Vec::new();
    tracked_files(&root(), &mut files);
    let holders: Vec<&PathBuf> = files
        .iter()
        .filter(|p| {
            std::fs::read(p)
                .map(|b| b.windows(16).any(|w| w == FIXED_KEY))
                .unwrap_or(false)
        })
        .collect();
    assert_eq!(holders.len(), 1, "{holders:?}");
    assert!(holders[0].ends_with("src/file/mod.rs"));
}

#[test]
fn the_vendor_file_module_does_no_io() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/file");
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
fn the_pack_adds_no_cipher_dependency() {
    let toml =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    for banned in ["aes", "cipher", "block-modes", "openssl", "ring"] {
        assert!(
            !toml.lines().any(|l| l.trim_start().starts_with(banned)),
            "{banned}"
        );
    }
}
