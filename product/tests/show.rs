//! Tests of the subcommand `show` (capability product-cli, H13.7 to H13.18). Every file is synthetic: the images come
//! from the generator in `conformance/directory/`, the containers are built with the pack's builder. No test opens a
//! device or talks to a radio.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use hydra_cli::show::{run_show, text_of, MAX_FILE_BYTES};
use hydra_cli::{show::Show, KIT, PRODUCT};
use hydra_pack::file::{build_with_image, parse, parse_with_key, FIXED_KEY};
use hydra_pack::image::read_directory;
use hydra_pack::layout::resolve;
use hydra_pack::secret::hidden_ranges;
use hydra_pack::secret::render::{render, Audience, Options};
use rigpack_cli::{run, Call, Extension, Values};
use serde_json::Value;

/// The render document of the pack with the user names of the layouts, as `show` gives it.
fn user_render(img: &[u8], audience: Audience) -> Value {
    hydra_cli::names::user_codeplug(&render(img, audience, &OPTIONS).unwrap())
}

const PLANT: &str = "c15a7e90b3d2f4a6e8091b2c3d4e5f60";

struct Out {
    code: u8,
    out: String,
    err: String,
}

fn go(args: &[&str]) -> Out {
    let mut full = vec!["hydra".to_owned()];
    full.extend(args.iter().map(|s| (*s).to_owned()));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&PRODUCT, &full, &mut out, &mut err);
    Out {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

fn conformance() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../conformance")
}

fn image(name: &str) -> Vec<u8> {
    std::fs::read(conformance().join("directory").join(name)).unwrap()
}

fn sample(name: &str) -> Vec<u8> {
    std::fs::read(conformance().join(name)).unwrap()
}

/// A folder of the test inside the system's temporary folder, removed at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("hydra-show-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> String {
        let p = self.0.join(name);
        std::fs::write(&p, bytes).unwrap();
        p.to_str().unwrap().to_owned()
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The synthetic key that the MANIFEST gives for a sample.
fn key_of(name: &str) -> [u8; 16] {
    let text = std::fs::read_to_string(conformance().join("MANIFEST.json")).unwrap();
    let line = text
        .lines()
        .find(|l| l.contains(&format!("\"file\": \"{name}\"")))
        .unwrap();
    let hex = line
        .split("\"key\": \"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    unhex(hex).try_into().unwrap()
}

/// A container of a sample, opened with its own key.
fn open_sample(name: &str) -> hydra_pack::file::VendorFile {
    let key = if name.starts_with("plain") {
        FIXED_KEY
    } else {
        key_of(name)
    };
    parse_with_key(&sample(name), &key).unwrap()
}

/// The image in a plain container and in a protected container (built for the key of the pack).
fn containers(img: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let make = |name: &str| build_with_image(&open_sample(name), img, &FIXED_KEY).unwrap();
    (make("plain_valid.sample"), make("protected_valid.sample"))
}

const OPTIONS: Options = Options {
    reveal_hidden: false,
    hide_unknown_content: true,
};

fn json_of(path: &str, shared: bool) -> Value {
    let mut args = vec!["show", path, "--json"];
    if shared {
        args.push("--shared");
    }
    let r = go(&args);
    assert_eq!(r.code, 0, "{}", r.err);
    serde_json::from_str(&r.out).unwrap()
}

fn text_run(path: &str, shared: bool) -> Out {
    let mut args = vec!["show", path];
    if shared {
        args.push("--shared");
    }
    go(&args)
}

// ---- forms of a byte pattern ------------------------------------------------------------------------------------------

fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Text, hex in both cases, and base64 at each alignment (only the characters that the pattern alone decides).
fn forms(b: &[u8]) -> Vec<String> {
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let mut v = vec![
        hex.to_uppercase(),
        hex,
        String::from_utf8_lossy(b).into_owned(),
    ];
    for a in 0..3usize {
        let s = base64(&[vec![0u8; a], b.to_vec()].concat());
        let (from, to) = ((8 * a).div_ceil(6), (8 * (a + b.len())) / 6);
        if from < to {
            v.push(s[from..to].to_owned());
        }
    }
    v
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn unhex(h: &str) -> Vec<u8> {
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn assert_absent(output: &str, pattern: &[u8], what: &str) {
    for f in forms(pattern) {
        assert!(!output.contains(&f), "{what}: {f}");
    }
}

// ---- REQ-1 ------------------------------------------------------------------------------------------------------------

#[test]
fn the_help_lists_show_and_the_command_takes_one_file_and_the_flag_shared() {
    let help = go(&["--help"]);
    assert_eq!(help.code, 0);
    assert!(
        help.out.contains("show") && help.out.contains("radio-info"),
        "{}",
        help.out
    );
    let r = go(&["show", "--help"]);
    assert_eq!(r.code, 0);
    assert!(
        r.out.contains("FILE") || r.out.contains("<file>") || r.out.contains("<FILE>"),
        "{}",
        r.out
    );
    assert!(r.out.contains("--shared"), "{}", r.out);
}

#[test]
fn a_usage_error_is_exit_2_and_has_no_result() {
    let s = Scratch::new("usage");
    let f = s.file("a.rcdb", &image("show_tables_basic.sample"));
    for args in [
        vec!["show"],
        vec!["show", f.as_str(), f.as_str()],
        vec!["show", f.as_str(), "--other"],
        vec!["show", f.as_str(), "--reveal"],
        vec!["show", f.as_str(), "--reveal-hidden"],
    ] {
        let r = go(&args);
        assert_eq!(r.code, 2, "{args:?}: {}", r.err);
        assert!(r.out.is_empty(), "{args:?}");
    }
}

#[test]
fn show_is_not_offered_over_mcp_and_the_kit_stays_empty() {
    assert_eq!(Show.mcp_tier().map(|_| ()), None);
    assert_eq!(Show.command().name, "show");
    assert!(PRODUCT.radios.is_empty());
    assert!(PRODUCT
        .extensions
        .iter()
        .any(|e| e.command().name == "show"));
    assert!(KIT.packs().is_empty() || format!("{:?}", KIT.packs()).len() < 4);
}

// ---- REQ-2, REQ-13 ----------------------------------------------------------------------------------------------------

#[test]
fn only_a_regular_file_is_opened_and_the_content_decides_the_kind() {
    let s = Scratch::new("kinds");
    let img = image("show_tables_basic.sample");
    let (plain, protected) = containers(&img);
    let bare_named_container = s.file("x.rcdb", &img);
    let container_without_extension = s.file("noext", &plain);
    let protected_file = s.file("p.rcdb", &protected);
    let kinds = |p: &str| {
        json_of(p, false)["file"]["kind"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(kinds(&bare_named_container), "bare");
    assert_eq!(kinds(&container_without_extension), "plain");
    assert_eq!(kinds(&protected_file), "protected");

    // a folder and a missing file
    for (path, code) in [
        (s.0.to_str().unwrap().to_owned(), "not_a_regular_file"),
        (s.path("missing"), "file_not_read"),
    ] {
        let r = go(&["show", &path, "--json"]);
        assert_eq!(r.code, 1);
        let v: Value = serde_json::from_str(&r.out).unwrap();
        assert_eq!(v["code"], code);
        let t = go(&["show", &path]);
        assert_eq!((t.code, t.out.as_str()), (1, ""));
    }
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_works_and_a_named_pipe_is_refused_without_blocking() {
    let s = Scratch::new("links");
    let real = s.file("real.rcdb", &image("show_tables_basic.sample"));
    let link = s.path("link.rcdb");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert_eq!(json_of(&link, false), json_of(&real, false));

    let fifo = s.path("pipe");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(made.success());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let r = go(&["show", &fifo, "--json"]);
        let _ = tx.send((r.code, r.out));
    });
    let (code, out) = rx
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("show blocked on a named pipe");
    assert_eq!(code, 1);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["code"], "not_a_regular_file");
}

#[test]
fn a_file_over_the_limit_is_refused_and_one_at_the_limit_is_read() {
    let s = Scratch::new("large");
    let path = s.path("big");
    let f = std::fs::File::create(&path).unwrap();
    f.set_len(MAX_FILE_BYTES + 1).unwrap();
    drop(f);
    let r = go(&["show", &path, "--json"]);
    assert_eq!(r.code, 1);
    let v: Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["code"], "file_too_large");
    // at the limit the file is read, and its content (zero bytes) is not a file of a known kind
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(MAX_FILE_BYTES)
        .unwrap();
    let r = go(&["show", &path, "--json"]);
    let v: Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!((r.code, v["code"].as_str()), (1, Some("kind_not_known")));
}

#[test]
fn the_input_and_its_folder_do_not_change() {
    let s = Scratch::new("readonly");
    let bytes = image("show_planted.sample");
    let f = s.file("in.rcdb", &bytes);
    let names = |d: &Path| -> BTreeSet<String> {
        std::fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    };
    let before = names(&s.0);
    for shared in [false, true] {
        text_run(&f, shared);
        json_of(&f, shared);
    }
    assert_eq!(std::fs::read(&f).unwrap(), bytes);
    assert_eq!(names(&s.0), before);
    let source =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/show.rs")).unwrap();
    // the one open is read-only
    assert!(source.contains("OpenOptions::new()") && source.contains(".read(true)"));
    for word in [
        ".append(",
        ".create(",
        ".truncate(",
        "File::create",
        "write(true)",
        "fs::write",
        "remove_file",
        "create_dir",
    ] {
        assert!(!source.contains(word), "{word}");
    }
}

// ---- REQ-3, REQ-10 ----------------------------------------------------------------------------------------------------

#[test]
fn the_json_has_the_two_members_and_the_codeplug_is_the_render_document() {
    let s = Scratch::new("json");
    for name in [
        "show_tables_basic.sample",
        "show_tables_values.sample",
        "show_tables_hidden.sample",
        "show_older.sample",
        "show_unknown.sample",
        "show_secret_all.sample",
        "dir_fault_show_finding.sample",
    ] {
        let img = image(name);
        let f = s.file("a.rcdb", &img);
        for (shared, audience) in [(false, Audience::Local), (true, Audience::Shared)] {
            let v = json_of(&f, shared);
            let keys: BTreeSet<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
            assert_eq!(keys, BTreeSet::from(["file", "codeplug"]), "{name}");
            assert_eq!(v["codeplug"], user_render(&img, audience), "{name}");
            assert!(v["codeplug"].get("hidden_values_included").is_none());
        }
    }
}

#[test]
fn a_bare_image_and_both_containers_give_the_same_codeplug() {
    let s = Scratch::new("containers");
    let img = image("show_tables_basic.sample");
    let (plain, protected) = containers(&img);
    let a = json_of(&s.file("a", &img), false);
    let b = json_of(&s.file("b", &plain), false);
    let c = json_of(&s.file("c", &protected), false);
    assert_eq!(a["codeplug"], b["codeplug"]);
    assert_eq!(a["codeplug"], c["codeplug"]);
    assert_eq!(a["file"]["kind"], "bare");
    assert_eq!(b["file"]["kind"], "plain");
    assert_eq!(c["file"]["kind"], "protected");
    assert_eq!(a["file"]["container_version"], Value::Null);
    assert_eq!(b["file"]["container_version"], 2);
    assert_eq!(a["file"]["file_size"], img.len());
    assert_eq!(a["file"]["image_size"], img.len());
    assert_eq!(b["file"]["file_size"], plain.len());
}

#[test]
fn the_product_holds_no_node_number_offset_or_range_list() {
    let source =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/show.rs")).unwrap();
    for word in [
        "read_directory",
        "hidden_ranges",
        "undecoded_ranges",
        "HEADER_FIELDS",
        "0x322",
        "0xC8",
    ] {
        assert!(!source.contains(word), "{word}");
    }
}

// ---- REQ-4, REQ-5, REQ-6, REQ-7 ---------------------------------------------------------------------------------------

#[test]
fn the_file_facts_are_in_both_forms_and_show_no_display_name_or_opaque_bytes() {
    let s = Scratch::new("facts");
    let img = image("show_planted.sample");
    let f = s.file("a", &img);
    let v = json_of(&f, false);
    let file = &v["file"];
    assert_eq!(file["kind"], "bare");
    assert_eq!(file["findings"], serde_json::json!([]));
    assert_eq!(file["section_a_length"], Value::Null);
    assert_eq!(file["extra_length"], 0);
    for key in ["model_code", "model_string", "firmware_version"] {
        assert_eq!(file[key]["status"], "unconfirmed", "{key}");
    }
    assert_eq!(file["model_code"]["text"], "SYN-DIR-A1");
    let t = text_run(&f, false);
    for line in [
        "kind: \"bare\"",
        "model code: \"SYN-DIR-A1\" (unconfirmed, ",
        "model string: \"Synthetic Directory Radio\" (unconfirmed, ",
        "extra bytes: 0 bytes",
    ] {
        assert!(t.out.contains(line), "{line}\n{}", t.out);
    }
    // the planted display name
    let name = "Planted Owner";
    for shared in [false, true] {
        for json in [false, true] {
            let r = if json {
                let mut a = vec!["show", f.as_str(), "--json"];
                if shared {
                    a.push("--shared");
                }
                go(&a)
            } else {
                text_run(&f, shared)
            };
            let all = format!("{}{}", r.out, r.err);
            assert!(!all.contains(name));
            assert_absent(&all, &utf16(name), "display name");
            assert_absent(&all, PLANT_BYTES, "planted pattern");
        }
    }
}

const PLANT_BYTES: &[u8] = &[
    0xc1, 0x5a, 0x7e, 0x90, 0xb3, 0xd2, 0xf4, 0xa6, 0xe8, 0x09, 0x1b, 0x2c, 0x3d, 0x4e, 0x5f, 0x60,
];

#[test]
fn the_container_sections_and_the_extra_bytes_show_their_length_only() {
    let s = Scratch::new("sections");
    let img = image("show_tables_basic.sample");
    let mut file = open_sample("protected_valid.sample");
    file.extra = b"EXTRAPLANTED!".to_vec();
    let sec_a = file.container.as_ref().unwrap().section_a.clone();
    let sec_b = file.container.as_ref().unwrap().section_b.clone();
    let bytes = build_with_image(&file, &img, &FIXED_KEY).unwrap();
    let f = s.file("c", &bytes);
    let v = json_of(&f, false);
    assert_eq!(v["file"]["section_a_length"], sec_a.len());
    assert_eq!(v["file"]["section_b_length"], sec_b.len());
    assert_eq!(v["file"]["extra_length"], 13);
    assert!(v["file"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x == "extra_bytes"));
    let t = text_run(&f, false);
    assert!(t.out.contains("extra bytes: 13 bytes"));
    // the text has the same facts as the JSON member
    let fv = &v["file"];
    for line in [
        format!("file size: {}", fv["file_size"]),
        format!("image size: {}", fv["image_size"]),
        format!("container version: {}", fv["container_version"]),
        format!("section A: {} bytes", sec_a.len()),
        format!("section B: {} bytes", sec_b.len()),
    ] {
        assert!(t.out.contains(&line), "{line}\n{}", t.out);
    }
    let findings_line = t
        .out
        .lines()
        .find(|l| l.trim_start().starts_with("findings:"))
        .expect("findings line");
    assert!(findings_line.contains("extra_bytes"), "{findings_line}");
    for r in [&t.out, &go(&["show", &f, "--json"]).out] {
        assert!(!r.contains("EXTRAPLANTED"));
        assert_absent(r, b"EXTRAPLANTED!", "extra bytes");
        for part in [&sec_a, &sec_b] {
            if part.len() >= 4 {
                assert_absent(r, part, "section");
            }
        }
    }
}

#[test]
fn local_is_the_default_and_shared_leaves_names_numbers_and_contacts_out() {
    let s = Scratch::new("shared");
    let img = image("show_tables_basic.sample");
    let f = s.file("a", &img);
    let local = json_of(&f, false);
    assert_eq!(local["codeplug"]["audience"], "local");
    assert!(local["codeplug"].get("tables").is_some());
    let shared = json_of(&f, true);
    assert_eq!(shared["codeplug"]["audience"], "shared");
    assert!(shared["codeplug"].get("tables").is_none());
    let t = text_run(&f, true);
    assert!(
        t.out.contains("names, numbers and contacts are left out"),
        "{}",
        t.out
    );
    for word in [
        "Simplex 1",
        "Zone East",
        "Contact One",
        "Weather",
        "Z\u{fc}rich",
    ] {
        assert!(
            !t.out.contains(word) && !shared.to_string().contains(word),
            "{word}"
        );
    }
    assert!(text_run(&f, false).out.contains("Simplex 1"));
    // two images that differ only in the content of the records
    let dir = read_directory(&img).unwrap();
    let mut other = img.clone();
    for m in &dir.modules {
        for n in &m.nodes {
            if [38u16, 39, 704].contains(&n.table_id) {
                let start = n.data_position as usize;
                for b in &mut other[start..start + n.data_len as usize] {
                    *b ^= 0x5A;
                }
            }
        }
    }
    assert_ne!(img, other);
    let g = s.file("b", &other);
    for json in [false, true] {
        let run = |p: &str| {
            if json {
                go(&["show", p, "--json", "--shared"])
            } else {
                text_run(p, true)
            }
        };
        let (x, y) = (run(&f), run(&g));
        assert_eq!((x.out, x.err), (y.out, y.err), "json {json}");
    }
}

fn markers_and_unknown(v: &Value, bad: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if let Some(u) = m.get("unknown_hex") {
                if !rigpack_codec::secrets::is_marker(u) {
                    bad.push(format!("{m:?}"));
                }
            }
            if m.contains_key("zero") || m.contains_key("sha256") || m.contains_key("b64z") {
                bad.push(format!("{m:?}"));
            }
            for x in m.values() {
                markers_and_unknown(x, bad);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| markers_and_unknown(x, bad)),
        _ => {}
    }
}

#[test]
fn a_hidden_range_and_unknown_bytes_never_show_content_in_any_form() {
    let s = Scratch::new("hidden");
    let mut checked = 0;
    for name in [
        "show_secret_all.sample",
        "show_planted.sample",
        "show_tables_basic.sample",
        "show_tables_hidden.sample",
        "show_older.sample",
        "show_unknown.sample",
    ] {
        let img = image(name);
        let f = s.file("a", &img);
        let dir = read_directory(&img).unwrap();
        let ranges = hidden_ranges(&dir, resolve(&dir).layout);
        let json_local = go(&["show", &f, "--json"]).out;
        let outputs = [
            text_run(&f, false).out,
            text_run(&f, true).out,
            json_local.clone(),
            go(&["show", &f, "--json", "--shared"]).out,
        ];
        for out in &outputs {
            for h in &ranges {
                let b = &img[h.position as usize..(h.position + h.length) as usize];
                for c in b.chunks(8).filter(|c| c.len() == 8) {
                    if img.windows(8).filter(|w| *w == c).count() == 1 {
                        assert_absent(out, c, name);
                        checked += 1;
                    }
                }
            }
            assert!(!out.contains("hidden_values_included"));
        }
        // the JSON has the marker in place of each range, and the text has a visible mark
        let v: Value = serde_json::from_str(&json_local).unwrap();
        assert!(json_local.contains("\"redacted\":true") == !ranges.is_empty());
        assert!(
            outputs[0].contains("[hidden]") == !ranges.is_empty(),
            "{name}"
        );
        let mut bad = Vec::new();
        markers_and_unknown(&v["codeplug"], &mut bad);
        assert!(bad.is_empty(), "{name}: {bad:?}");
        // the planted pattern is in the unknown bytes of a table record, of another node and of the header
        if name == "show_planted.sample" {
            for out in &outputs {
                assert_absent(out, PLANT_BYTES, name);
            }
            assert!(img.windows(16).any(|w| w == PLANT_BYTES));
        }
    }
    assert!(checked > 200, "{checked}");
}

// ---- REQ-8, REQ-9 -----------------------------------------------------------------------------------------------------

fn strings_of(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if k == "value" || k == "label" {
                    if let Value::String(s) = x {
                        out.push(s.clone());
                    }
                }
                strings_of(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| strings_of(x, out)),
        _ => {}
    }
}

#[test]
fn every_table_field_mark_and_reference_of_the_table_images_is_in_the_text() {
    let s = Scratch::new("tables");
    for name in [
        "show_tables_basic.sample",
        "show_tables_values.sample",
        "show_tables_hidden.sample",
        "show_tables_escape.sample",
    ] {
        let f = s.file("a", &image(name));
        let v = json_of(&f, false);
        let text = text_run(&f, false).out;
        let tables = &v["codeplug"]["tables"];
        assert!(tables.is_object(), "{name}");
        let mut strings = Vec::new();
        strings_of(tables, &mut strings);
        assert!(!strings.is_empty());
        for st in strings {
            assert!(text.contains(&format!("{st:?}")), "{name}: {st:?}\n{text}");
        }
        for table in ["digital_channels", "analog_channels", "contacts", "zones"] {
            assert!(text.contains(&format!("{table}:")), "{name} {table}");
        }
        // the marks and the status unconfirmed
        let json = tables.to_string();
        for mark in [
            "not_known",
            "not_decoded",
            "control_character",
            "bytes_after_terminator",
            "not_resolved",
            "unconfirmed",
        ] {
            if json.contains(mark) {
                assert!(text.contains(mark), "{name}: {mark}");
            }
        }
        assert!(!text.contains("redacted"));
    }
    let values = text_run(&s.file("v", &image("show_tables_values.sample")), false).out;
    for mark in [
        "not_known",
        "control_character",
        "not_decoded",
        "not_resolved=true",
    ] {
        assert!(values.contains(mark), "{mark}\n{values}");
    }
}

#[test]
fn the_formatter_shows_a_table_and_a_field_that_it_does_not_know() {
    let img = image("show_tables_basic.sample");
    let file = parse(&img).unwrap();
    let mut doc = render(&file.image, Audience::Local, &OPTIONS).unwrap();
    doc["tables"]["extra_table"] = serde_json::json!([
        {"position": 1, "fields": [{"name": "extra_field_name", "offset": 3, "length": 2, "status": "confirmed", "value": "extra value", "hex": "00ff"}]}
    ]);
    let facts = serde_json::json!({"kind": "bare", "file_size": 1, "image_size": 1, "container_version": null, "findings": [],
        "section_a_length": null, "section_b_length": null, "extra_length": 0,
        "model_code": {"text": null, "status": "unconfirmed"}, "model_string": {"text": null, "status": "unconfirmed"},
        "firmware_version": {"text": null, "status": "unconfirmed"}});
    let text = text_of(&facts, &doc);
    assert!(
        text.contains("extra_table:") && text.contains("extra_field_name"),
        "{text}"
    );
    assert!(text.contains("\"extra value\""));
    // a hex value shows its length, not its digits
    assert!(text.contains("[hex, 2 bytes]") && !text.contains("00ff"));
}

#[test]
fn a_layout_without_tables_gives_a_line_that_says_so_and_exit_0() {
    let s = Scratch::new("notables");
    for (name, line, other) in [
        (
            "show_older.sample",
            "tables: none (the layout has no tables)",
            "not known",
        ),
        (
            "show_unknown.sample",
            "tables: none (the layout is not known)",
            "has no tables",
        ),
    ] {
        let f = s.file("a", &image(name));
        for shared in [false, true] {
            let r = text_run(&f, shared);
            assert_eq!(r.code, 0, "{name}");
            assert!(r.out.contains(line), "{name}\n{}", r.out);
            assert!(!r.out.contains(other) && !r.out.contains("left out of shared"));
        }
        assert_eq!(json_of(&f, false)["codeplug"].get("tables"), None);
    }
    // a layout that has tables, in shared output: the tables are left out
    let f = s.file("b", &image("show_tables_basic.sample"));
    let r = text_run(&f, true);
    assert_eq!(r.code, 0);
    assert!(
        r.out.contains("tables: left out of shared output") && !r.out.contains("has no tables"),
        "{}",
        r.out
    );
}

#[test]
fn each_node_line_has_the_counts_that_the_document_sums_to() {
    let s = Scratch::new("nodes");
    for name in [
        "show_tables_basic.sample",
        "show_fields_basic.sample",
        "show_secret_all.sample",
        "show_planted.sample",
        "dir_fault_show_finding.sample",
    ] {
        let f = s.file("a", &image(name));
        let v = json_of(&f, false);
        let text = text_run(&f, false).out;
        let mut lines = 0;
        for m in v["codeplug"]["modules"].as_array().unwrap() {
            for n in m["nodes"].as_array().unwrap() {
                // each byte of the node counts once: 1 decoded, 2 unknown (also with some unknown bits), 3 hidden
                let mut total = [0u64; 4];
                let mut count =
                    |bytes: &[u8]| bytes.iter().for_each(|b| total[usize::from(*b)] += 1);
                let paint = |bytes: &mut Vec<u8>, at: u64, len: u64, to: u8| {
                    for b in &mut bytes[at as usize..(at + len) as usize] {
                        *b = (*b).max(to);
                    }
                };
                let entry = |bytes: &mut Vec<u8>, e: &Value| {
                    let to = if e.get("unknown_hex").is_some() { 3 } else { 2 };
                    paint(
                        bytes,
                        e["offset"].as_u64().unwrap(),
                        e["length"].as_u64().unwrap(),
                        to,
                    );
                };
                for r in n["records"].as_array().unwrap() {
                    let mut bytes = vec![0u8; r["length"].as_u64().unwrap() as usize];
                    for fld in r["fields"].as_array().unwrap() {
                        let (at, width) = (
                            fld["offset"].as_u64().unwrap(),
                            fld["length"].as_u64().unwrap(),
                        );
                        if fld.get("absent").is_some() {
                            continue;
                        }
                        if fld
                            .get("hex")
                            .is_some_and(rigpack_codec::secrets::is_marker)
                        {
                            paint(&mut bytes, at, width, 3);
                            continue;
                        }
                        let own = fld
                            .get("hex")
                            .map_or(width, |h| h.as_str().unwrap().len() as u64 / 2);
                        paint(&mut bytes, at, own, 1);
                        let tail = fld.get("tail_hex").map_or(2, |t| {
                            if rigpack_codec::secrets::is_marker(t) {
                                3
                            } else {
                                2
                            }
                        });
                        paint(&mut bytes, at + own, width - own, tail);
                    }
                    r["unknown"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .for_each(|e| entry(&mut bytes, e));
                    for u in r["unknown_bits"].as_array().into_iter().flatten() {
                        paint(&mut bytes, u["offset"].as_u64().unwrap(), 1, 2);
                    }
                    count(&bytes);
                }
                if let Some(rest) = n["rest"].get("unknown") {
                    let mut bytes = vec![0u8; n["data_length"].as_u64().unwrap() as usize];
                    rest.as_array()
                        .unwrap()
                        .iter()
                        .for_each(|e| entry(&mut bytes, e));
                    count(&bytes);
                }
                let (decoded, unknown, hidden) = (total[1], total[2], total[3]);
                // the three counts add up to the data length of the node
                assert_eq!(
                    decoded + unknown + hidden,
                    n["data_length"].as_u64().unwrap(),
                    "{name}"
                );
                let line = format!(
                    "module {} node {}: records={} data_length={} decoded={decoded} unknown={unknown} hidden={hidden}",
                    m["module"], n["node"], n["record_count"], n["data_length"]
                );
                assert!(text.contains(&line), "{name}: {line}\n{text}");
                lines += 1;
            }
        }
        assert!(lines >= 5);
    }
}

#[test]
fn text_from_the_file_is_quoted_and_every_character_that_does_not_print_is_escaped() {
    let s = Scratch::new("escape");
    let mut img = image("show_tables_escape.sample");
    let put = |img: &mut Vec<u8>, at: usize, len: usize, text: &[u8]| {
        let mut v = text.to_vec();
        v.resize(len, 0);
        img[at..at + len].copy_from_slice(&v);
    };
    put(&mut img, 0x3C, 28, b"M\x1b[31m\x07 \"q\" \x7f");
    put(&mut img, 0x6C, 12, b"1.\x08\x0b\x0c\x1b[0m\"x");
    let f = s.file("a", &img);
    let r = text_run(&f, false);
    assert_eq!(r.code, 0);
    for c in [
        '\u{202e}', '\u{200b}', '\u{1b}', '\u{7}', '\u{7f}', '\u{8}', '\r', '\u{200e}', '\u{2066}',
    ] {
        assert!(!r.out.contains(c), "raw {c:?} in the text");
    }
    assert!(r.out.chars().all(|c| c == '\n' || !c.is_control()));
    assert!(
        r.out.contains("\\u{202e}") && r.out.contains("\\u{200b}"),
        "{}",
        r.out
    );
    assert!(
        r.out.contains("\\\"q\\\"") || r.out.contains("\\u{1b}"),
        "{}",
        r.out
    );
    assert!(
        r.out
            .contains("model string: \"M\\u{1b}[31m\\u{7} \\\"q\\\" \\u{7f}"),
        "{}",
        r.out
    );
    assert!(r.out.contains("firmware version: \"1.\\u{8}"), "{}", r.out);
    // the name with a direction mark, a zero-width character and a quote
    assert!(
        r.out.contains("Dir\\u{202e}Mark\\u{200b}ZW\\\"Q"),
        "{}",
        r.out
    );
}

// ---- REQ-11, REQ-12 ---------------------------------------------------------------------------------------------------

#[test]
fn the_notice_is_one_line_on_stderr_for_a_local_run_and_none_for_shared() {
    let s = Scratch::new("notice");
    let f = s.file("a", &image("show_tables_basic.sample"));
    for json in [false, true] {
        let mk = |shared: bool| {
            let mut a = vec!["show", f.as_str()];
            if json {
                a.push("--json");
            }
            if shared {
                a.push("--shared");
            }
            go(&a)
        };
        let local = mk(false);
        assert_eq!(local.err.lines().count(), 1, "{}", local.err);
        assert!(
            local.err.contains("--shared")
                && local.err.contains("names")
                && local.err.contains("private")
        );
        assert!(mk(true).err.is_empty());
    }
}

#[test]
fn a_refusal_gives_the_packs_reason_or_a_code_of_the_product_and_no_content() {
    let s = Scratch::new("refusals");
    let mut cases: Vec<(String, Vec<u8>)> = Vec::new();
    for name in [
        "damage_header_short.sample",
        "damage_tag_a.sample",
        "damage_section_a_short.sample",
        "damage_body_short.sample",
        "unknown_file.sample",
        "bare_variant.sample",
        "protected_other_key.sample",
    ] {
        cases.push((name.to_owned(), sample(name)));
    }
    cases.push(("empty".to_owned(), Vec::new()));
    cases.push(("dir_narrow".to_owned(), image("dir_narrow.sample")));
    let mut short = image("show_tables_basic.sample");
    short.truncate(0x40);
    cases.push(("short image".to_owned(), short));
    for (name, bytes) in cases {
        let f = s.file("a b.rcdb", &bytes);
        let expect = match parse(&bytes) {
            Err(e) => e.reason().to_owned(),
            Ok(file) => render(&file.image, Audience::Local, &OPTIONS)
                .unwrap_err()
                .reason()
                .to_owned(),
        };
        let json = go(&["show", &f, "--json"]);
        assert_eq!(json.code, 1, "{name}");
        let v: Value = serde_json::from_str(&json.out).unwrap();
        let keys: BTreeSet<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, BTreeSet::from(["code", "message"]), "{name}");
        assert_eq!(v["code"], expect.as_str(), "{name}");
        assert!(!json.out.contains(&f) && !json.out.contains("a b.rcdb"));
        assert!(json.err.is_empty(), "{name}: {}", json.err);
        let text = go(&["show", &f]);
        assert_eq!((text.code, text.out.as_str()), (1, ""), "{name}");
        assert!(
            text.err.contains(&f) && text.err.contains(&expect),
            "{name}: {}",
            text.err
        );
    }
}

struct Failing(std::io::ErrorKind);

impl Write for Failing {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(self.0.into())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Err(self.0.into())
    }
}

#[test]
fn images_with_findings_an_unknown_layout_or_no_table_exit_0_and_a_failed_write_gives_1_but_a_closed_pipe_0(
) {
    let s = Scratch::new("exit");
    for name in [
        "dir_fault_show_finding.sample",
        "show_unknown.sample",
        "show_older.sample",
    ] {
        let f = s.file("a", &image(name));
        assert_eq!(text_run(&f, false).code, 0, "{name}");
        assert_eq!(text_run(&f, true).code, 0, "{name}");
    }
    let finding = json_of(&s.file("f", &image("dir_fault_show_finding.sample")), false);
    assert!(!finding["codeplug"]["findings"]
        .as_array()
        .unwrap()
        .is_empty());

    let f = s.file("w", &image("show_tables_basic.sample"));
    for (kind, code, quiet) in [
        (std::io::ErrorKind::BrokenPipe, 0, true),
        (std::io::ErrorKind::PermissionDenied, 1, false),
        (std::io::ErrorKind::Other, 1, false),
    ] {
        for json in [false, true] {
            let values = Values::default();
            let (mut out, mut err) = (Failing(kind), Vec::new());
            let mut call = Call {
                kit: &KIT,
                json,
                values: &values,
                out: &mut out,
                err: &mut err,
            };
            assert_eq!(run_show(&mut call, Path::new(&f), false), code, "{kind:?}");
            assert_eq!(
                err.is_empty(),
                quiet,
                "{kind:?}: {}",
                String::from_utf8_lossy(&err)
            );
        }
    }
    // an empty file and a pipe or a folder give 1, with no stdout in text mode
    assert_eq!(text_run(&s.file("e", b""), false).code, 1);
}

// ---- REQ-15 -----------------------------------------------------------------------------------------------------------

fn quiet(bytes: &[u8], path: &str) -> (u8, String) {
    std::fs::write(path, bytes).unwrap();
    let values = Values::default();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut code = 0;
    for shared in [false, true] {
        let mut call = Call {
            kit: &KIT,
            json: shared,
            values: &values,
            out: &mut out,
            err: &mut err,
        };
        code = run_show(&mut call, Path::new(path), shared);
        assert!(code == 0 || code == 1, "exit code {code}");
    }
    (
        code,
        String::from_utf8_lossy(&[out, err].concat()).into_owned(),
    )
}

#[test]
fn cut_files_and_files_with_a_flipped_byte_give_a_result_or_a_refusal_and_never_a_planted_pattern()
{
    let s = Scratch::new("fuzz");
    let path = s.path("f");
    let planted = image("show_planted.sample");
    let all = image("show_secret_all.sample");
    let mut runs = 0;
    for img in [&planted, &all] {
        let (plain, protected) = containers(img);
        for bytes in [img.clone(), plain, protected] {
            let step = (bytes.len() / 45).max(1);
            let mut cuts: Vec<usize> = (0..bytes.len()).step_by(step).collect();
            cuts.extend([
                1,
                2,
                5,
                6,
                0x23,
                0x24,
                0x25,
                0xC7,
                0xC8,
                0xC9,
                bytes.len() - 1,
            ]);
            for cut in cuts {
                let (_, out) = quiet(&bytes[..cut.min(bytes.len())], &path);
                assert_absent(&out, PLANT_BYTES, "cut");
                runs += 1;
            }
            let mut flips: Vec<usize> = (0..bytes.len()).step_by(step).collect();
            flips.extend([
                0, 1, 2, 5, 0x14, 0x18, 0x1C, 0x20, 0x24, 0xC4, 0xC5, 0xC6, 0xC7,
            ]);
            for at in flips {
                let mut b = bytes.clone();
                b[at] ^= 0xFF;
                let (_, out) = quiet(&b, &path);
                assert_absent(&out, PLANT_BYTES, "flip");
                runs += 1;
            }
        }
    }
    assert!(runs > 500);
    // the planted pattern of the unknown bytes is in the image
    assert!(planted.windows(16).any(|w| w == PLANT_BYTES));
    assert_eq!(unhex(PLANT), PLANT_BYTES);
}

// ---- the repair -------------------------------------------------------------------------------------------------------

#[test]
fn the_error_line_escapes_the_path_and_the_json_leaves_it_out() {
    let s = Scratch::new("escpath");
    // a name with a line break, an escape character and a direction mark: no file of it exists
    let path = format!("{}/a\nb\u{1b}c\u{200f}d", s.0.display());
    let t = go(&["show", &path]);
    assert_eq!((t.code, t.out.as_str()), (1, ""));
    assert_eq!(t.err.lines().count(), 1, "{:?}", t.err);
    for c in ['\u{1b}', '\u{200f}'] {
        assert!(!t.err.contains(c), "raw {c:?}");
    }
    assert_eq!(t.err.matches('\n').count(), 1, "only the end of the line");
    for part in ["\\n", "\\u{1b}", "\\u{200f}", "file_not_read"] {
        assert!(t.err.contains(part), "{part}: {}", t.err);
    }
    let j = go(&["show", &path, "--json"]);
    assert_eq!(j.code, 1);
    let v: Value = serde_json::from_str(&j.out).unwrap();
    let keys: BTreeSet<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, BTreeSet::from(["code", "message"]));
    assert!(!j.out.contains("a\\nb") && !j.out.contains(&s.0.display().to_string()));
}

#[cfg(unix)]
#[test]
fn the_open_step_refuses_a_pipe_without_waiting_for_a_writer() {
    let s = Scratch::new("openpipe");
    let fifo = s.path("pipe");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(made.success());
    let (tx, rx) = std::sync::mpsc::channel();
    let p = fifo.clone();
    std::thread::spawn(move || {
        let r = hydra_cli::show::open_regular(Path::new(&p));
        let _ = tx.send(r.err().map(|e| e.code));
    });
    let code = rx
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("the open step blocked on a named pipe");
    assert_eq!(code, Some("not_a_regular_file"));
    // a regular file passes
    let f = s.file("a.rcdb", b"x");
    assert!(hydra_cli::show::open_regular(Path::new(&f)).is_ok());
}

#[test]
fn the_product_adds_no_dependency_for_the_open() {
    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    assert!(
        !manifest.contains("libc") && !manifest.contains("nix") && !manifest.contains("rustix")
    );
}

/// An image of the first family with text, zero bytes and planted bytes in the header values.
fn header_planted() -> Vec<u8> {
    let mut img = image("show_tables_basic.sample");
    let mut put = |at: usize, len: usize, v: &[u8]| {
        let mut b = v.to_vec();
        b.resize(len, 0);
        img[at..at + len].copy_from_slice(&b);
    };
    put(0x0B, 16, b"MC-1\0\0TAILONE!!");
    put(0x3C, 28, b"Model String\0\0tail-two-text");
    put(0x6C, 12, b"v\xc3\xa4\0\xaa\xbb\xcc");
    img
}

#[test]
fn a_header_text_shows_up_to_the_first_zero_byte_and_the_rest_by_count_only() {
    let s = Scratch::new("headers");
    let f = s.file("a.rcdb", &header_planted());
    let tails: [&[u8]; 3] = [b"TAILONE!!", b"tail-two-text", &[0xaa, 0xbb, 0xcc]];
    for shared in [false, true] {
        let v = json_of(&f, shared);
        let file = &v["file"];
        for (key, text, rest) in [
            ("model_code", Value::from("MC-1"), 11),
            ("model_string", Value::from("Model String"), 15),
            ("firmware_version", Value::Null, 8),
        ] {
            let keys: BTreeSet<&str> = file[key]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            assert_eq!(
                keys,
                BTreeSet::from(["text", "rest_length", "status"]),
                "{key}"
            );
            assert_eq!(file[key]["text"], text, "{key}");
            assert_eq!(file[key]["rest_length"], rest, "{key}");
            assert_eq!(file[key]["status"], "unconfirmed");
        }
        let t = text_run(&f, shared);
        for line in [
            "model code: \"MC-1\" (unconfirmed, 11 bytes after the first zero byte)",
            "model string: \"Model String\" (unconfirmed, 15 bytes after the first zero byte)",
            "firmware version: none (unconfirmed, 8 bytes after the first zero byte)",
        ] {
            assert!(t.out.contains(line), "{line}\n{}", t.out);
        }
        let json = go(&[
            "show",
            &f,
            "--json",
            if shared { "--shared" } else { "--json" },
        ]);
        for output in [t.out.clone() + &t.err, json.out + &json.err] {
            for tail in tails {
                assert_absent(&output, tail, "header rest");
            }
        }
    }
}

#[test]
fn the_codeplug_member_equals_the_render_document_with_the_option_on_for_the_same_audience() {
    let s = Scratch::new("render");
    let img = header_planted();
    let f = s.file("a.rcdb", &img);
    for (shared, audience) in [(false, Audience::Local), (true, Audience::Shared)] {
        assert_eq!(json_of(&f, shared)["codeplug"], user_render(&img, audience));
    }
}

/// The first name of the contacts table of the image has bytes after its end: a known pattern replaces them.
fn after_terminator_image() -> Vec<u8> {
    let mut img = image("show_tables_basic.sample");
    let mut name = utf16("Contact One");
    name.extend([0, 0]);
    let at = img
        .windows(name.len())
        .position(|w| w == name.as_slice())
        .unwrap()
        + name.len();
    img[at..at + 8].copy_from_slice(&[0xc1, 0x5a, 0x7e, 0x90, 0xb3, 0xd2, 0xf4, 0xa6]);
    img
}

#[test]
fn the_bytes_after_the_end_of_a_name_show_as_a_mark_and_a_length_in_the_text_and_never_as_hex() {
    let s = Scratch::new("after");
    let f = s.file("a.rcdb", &after_terminator_image());
    let pattern = [0xc1u8, 0x5a, 0x7e, 0x90, 0xb3, 0xd2, 0xf4, 0xa6];
    let v = json_of(&f, false);
    // the JSON keeps the bytes as the pack gives them
    assert!(v["codeplug"]["tables"]["contacts"]
        .to_string()
        .contains("c15a7e90b3d2f4a6"));
    let t = text_run(&f, false);
    assert_eq!(t.code, 0);
    assert!(
        t.out.contains("bytes_after_terminator") && t.out.contains("[hex, 8 bytes]"),
        "{}",
        t.out
    );
    assert_absent(&t.out, &pattern, "bytes after the end of a name");
}

#[test]
fn the_findings_of_the_codeplug_are_in_the_text() {
    let s = Scratch::new("findings");
    let f = s.file("a.rcdb", &image("dir_fault_show_finding.sample"));
    let v = json_of(&f, false);
    let kinds: Vec<String> = v["codeplug"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["kind"].as_str().unwrap().to_owned())
        .collect();
    assert!(!kinds.is_empty());
    let text = text_run(&f, false).out;
    let part = text.split("codeplug:\n").nth(1).unwrap();
    let line = part
        .lines()
        .find(|l| l.trim_start().starts_with("findings:"))
        .expect("no findings line in the codeplug part");
    for k in kinds {
        assert!(line.contains(&k), "{k}: {line}");
    }
}

#[test]
fn the_status_unconfirmed_is_in_the_table_fields_of_the_text() {
    let s = Scratch::new("status");
    let f = s.file("a.rcdb", &image("show_tables_basic.sample"));
    let v = json_of(&f, false);
    let mut count = 0;
    fn walk(v: &Value, count: &mut usize) {
        match v {
            Value::Object(m) => {
                if m.get("status").and_then(Value::as_str) == Some("unconfirmed") {
                    *count += 1;
                }
                m.values().for_each(|x| walk(x, count));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, count)),
            _ => {}
        }
    }
    walk(&v["codeplug"]["tables"], &mut count);
    assert!(count > 0);
    let text = text_run(&f, false).out;
    let part = text.split("tables:").nth(1).unwrap();
    assert!(part.matches("unconfirmed").count() >= count, "{part}");
}

#[test]
fn the_readme_and_the_tests_use_one_extension_for_vendor_files() {
    let readme =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../README.md"))
            .unwrap();
    for word in [
        "channel fields",
        "contact fields",
        "[hidden]",
        "unconfirmed",
        "deleted entries",
        "private",
    ] {
        assert!(readme.contains(word), "{word}");
    }
    assert!(!readme.contains("names, zones and zone members"));
    assert!(readme.contains("show codeplug.rcdb") && !readme.contains("codeplug.rdt"));
    let source =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/show.rs"))
            .unwrap();
    // every file name given to the scratch folder has the extension rcdb or none
    for part in source.split("s.file(\"").skip(1) {
        let name = part.split('"').next().unwrap();
        if let Some((_, ext)) = name.rsplit_once('.') {
            assert_eq!(ext, "rcdb", "{name}");
        }
    }
}

/// The image with every unknown bit of every live record of nodes 38, 39 and 704 set, or clear.
fn unknown_bits_to(name: &str, set: bool) -> Vec<u8> {
    use hydra_pack::layout::{declared_fields, decode_record, LayoutId};
    let bytes = image(name);
    let dir = read_directory(&bytes).unwrap();
    let mut out = bytes.clone();
    for n in dir.modules.iter().flat_map(|m| &m.nodes) {
        if ![38u16, 39, 704].contains(&n.table_id) {
            continue;
        }
        for l in &n.live {
            let r = &n.records[l.physical];
            let at = n.data_position as usize + l.physical * r.bytes.len();
            let d = decode_record(
                declared_fields(Some(LayoutId::FirstFamily), n.table_id),
                r.bytes,
            );
            for u in d.unknown_bits {
                let b = &mut out[at + u.offset];
                *b = if set { *b | u.mask } else { *b & !u.mask };
            }
        }
    }
    out
}

#[test]
fn the_new_fields_are_in_the_text_and_the_unknown_bits_are_not() {
    let s = Scratch::new("fields");
    let f = s.file("a", &image("show_fields_basic.sample"));
    let text = text_run(&f, false).out;
    for want in [
        "receive_frequency",
        "438500000",
        "CTCSS 88.5 Hz",
        "colour_code",
        "slot",
        "transmit_contact",
        "Contact 2",
        "call_id",
        "phone_number",
        "decoded=",
    ] {
        assert!(text.contains(want), "{want}\n{text}");
    }
    // the text has no hex run and no content of the unknown bits
    let run = text
        .as_bytes()
        .windows(16)
        .any(|w| w.iter().all(u8::is_ascii_hexdigit) && !w.iter().all(u8::is_ascii_digit));
    assert!(!run, "{text}");
    // each node line adds up, and byte +0x37 of node 38 is an unknown byte
    let v = json_of(&f, false);
    let node38 = v["codeplug"]["modules"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["node"] == 38)
        .unwrap()
        .clone();
    let r = &node38["records"][0];
    assert!(r["unknown_bits"]
        .as_array()
        .unwrap()
        .iter()
        .any(|u| u["offset"] == 0x37 && u["mask"] == 0xF0));
    for line in text
        .lines()
        .filter(|l| l.contains(" node ") && l.contains("decoded="))
    {
        let num = |k: &str| -> u64 {
            let at = line.find(&format!(" {k}=")).unwrap() + k.len() + 2;
            line[at..].split(' ').next().unwrap().parse().unwrap()
        };
        assert_eq!(
            num("decoded") + num("unknown") + num("hidden"),
            num("data_length"),
            "{line}"
        );
    }
    // all unknown bits set or clear give the same document and the same text
    for shared in [false, true] {
        let set = s.file("set", &unknown_bits_to("show_fields_basic.sample", true));
        let clear = s.file("clear", &unknown_bits_to("show_fields_basic.sample", false));
        assert_eq!(text_run(&set, shared).out, text_run(&clear, shared).out);
        assert_eq!(
            json_of(&set, shared)["codeplug"],
            json_of(&clear, shared)["codeplug"]
        );
    }
}

// REQ-4, REQ-5
#[test]
fn the_layouts_and_the_findings_have_the_user_names() {
    let s = Scratch::new("layouts");
    let mut seen = BTreeSet::new();
    let mut entries: Vec<_> = std::fs::read_dir(conformance().join("directory"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".sample"))
        .collect();
    entries.sort();
    for name in entries {
        let img = image(&name);
        let Ok(doc) = render(&img, Audience::Local, &OPTIONS) else {
            continue;
        };
        let f = s.file("a.rcdb", &img);
        let Ok(v) = serde_json::from_str::<Value>(&go(&["show", &f, "--json"]).out) else {
            continue;
        };
        if v.get("codeplug").is_none() {
            continue;
        }
        let internal = doc["layout"].as_str().unwrap();
        let user = v["codeplug"]["layout"].as_str().unwrap();
        let want = match internal {
            "first_family" => "HP7/HM7",
            "older_family" => "older series",
            "older_variant_a" => "older series, variant A",
            "older_variant_b" => "older series, variant B",
            _ => "not known",
        };
        assert_eq!(user, want, "{name}");
        seen.insert(want);
        for finding in v["codeplug"]["findings"].as_array().unwrap() {
            assert!(finding.get("family").is_none(), "{name}: {finding}");
            if finding.get("layout").is_some() {
                assert!(finding.get("series").is_some(), "{name}: {finding}");
                assert!(finding["status"].is_string());
                let l = finding["layout"].as_str().unwrap();
                assert!(!l.contains('_'), "{name}: {l}");
            }
        }
        // apart from the names, the codeplug is the pack's document
        assert_eq!(v["codeplug"], user_render(&img, Audience::Local), "{name}");
        // the output shows none of the pack's internal names
        let text = text_run(&f, false).out;
        let json = v.to_string();
        for banned in [
            "first family",
            "older family",
            "first_family",
            "older_family",
            "older_variant",
        ] {
            assert!(
                !text.contains(banned) && !json.contains(banned),
                "{name}: {banned}"
            );
        }
    }
    assert!(
        seen.contains("HP7/HM7") && seen.contains("not known"),
        "{seen:?}"
    );
    assert!(seen.contains("older series"), "{seen:?}");
}
