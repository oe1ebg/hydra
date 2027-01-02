//! Tests of the wasm crate's native function (capability `product-web`). Every file is synthetic. No test opens a
//! device or talks to a radio.

use std::path::{Path, PathBuf};

use hydra_cli::PRODUCT;
use hydra_pack::file::{build_with_image, parse_with_key, FIXED_KEY};
use hydra_web_wasm::{show_text, show_value};
use rigpack_cli::run;
use serde_json::Value;

const PLANT_BYTES: &[u8] = &[
    0xc1, 0x5a, 0x7e, 0x90, 0xb3, 0xd2, 0xf4, 0xa6, 0xe8, 0x09, 0x1b, 0x2c, 0x3d, 0x4e, 0x5f, 0x60,
];

fn conformance() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance")
}

/// The files of a folder that have one of the extensions, sorted.
fn files_of(dir: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| extensions.contains(&e))
        })
        .collect();
    v.sort();
    v
}

/// The stdout of `hydra show --json`, with `--shared` when `shared` is set, for the file at `path`, as a value.
fn program_value(path: &Path, shared: bool) -> Value {
    let mut args: Vec<String> = ["hydra", "show"].iter().map(|s| (*s).to_owned()).collect();
    if shared {
        args.push("--shared".to_owned());
    }
    args.push("--json".to_owned());
    args.push(path.to_str().unwrap().to_owned());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    run(&PRODUCT, &args, &mut out, &mut err);
    serde_json::from_slice(&out).unwrap()
}

fn all_files() -> Vec<PathBuf> {
    let mut v = files_of(&conformance(), &["sample", "rcdx"]);
    v.extend(files_of(&conformance().join("directory"), &["sample"]));
    v
}

#[test]
fn the_function_gives_the_value_of_show_json_for_every_synthetic_file_in_both_audiences() {
    let files = all_files();
    assert!(files.len() > 100);
    let (mut accepted, mut refused) = (0, 0);
    let mut with_tables = 0;
    for path in &files {
        let bytes = std::fs::read(path).unwrap();
        let mut refused_here = false;
        for shared in [false, true] {
            let mine = show_value(&bytes, shared);
            assert_eq!(
                mine,
                program_value(path, shared),
                "{} shared={shared}",
                path.display()
            );
            // the text parses to the same value
            assert_eq!(
                serde_json::from_str::<Value>(&show_text(&bytes, shared)).unwrap(),
                mine
            );
            let keys: Vec<&String> = mine.as_object().unwrap().keys().collect();
            if mine.get("file").is_some() {
                assert_eq!(keys, ["codeplug", "file"], "{}", path.display());
                let audience = if shared { "shared" } else { "local" };
                assert_eq!(mine["codeplug"]["audience"], audience);
                if shared {
                    assert!(mine["codeplug"].get("tables").is_none());
                } else if mine["codeplug"].get("tables").is_some() {
                    with_tables += 1;
                }
            } else {
                assert_eq!(keys, ["code", "message"], "{}", path.display());
                refused_here = true;
            }
        }
        // a refusal is the same in both audiences
        assert_eq!(
            show_value(&bytes, false).get("file").is_none(),
            refused_here
        );
        if refused_here {
            assert_eq!(show_value(&bytes, false), show_value(&bytes, true));
            refused += 1;
        } else {
            accepted += 1;
        }
    }
    assert!(with_tables > 0);
    assert!(
        accepted > 15 && refused > 50,
        "{accepted} accepted, {refused} refused"
    );
}

#[test]
fn the_second_extension_gives_the_object_of_the_plain_container() {
    let rcdx = std::fs::read(conformance().join("plain_second_extension.rcdx")).unwrap();
    let plain = std::fs::read(conformance().join("plain_valid.sample")).unwrap();
    assert_eq!(rcdx, plain);
    let value = show_value(&rcdx, true);
    assert_eq!(value["file"]["kind"], "plain");
    assert_eq!(value, show_value(&plain, true));
    assert_eq!(
        value,
        program_value(&conformance().join("plain_second_extension.rcdx"), true)
    );
}

#[test]
fn a_refused_file_gives_the_error_object_of_the_program() {
    for name in [
        "damage_tag_a.sample",
        "damage_body_short.sample",
        "unknown_file.sample",
        "plain_variant.sample",
        "protected_other_key.sample",
        "bare_short_image.sample",
    ] {
        let path = conformance().join(name);
        for shared in [false, true] {
            let mine = show_value(&std::fs::read(&path).unwrap(), shared);
            let keys: Vec<&String> = mine.as_object().unwrap().keys().collect();
            if keys == ["code", "message"] {
                assert_eq!(mine, program_value(&path, shared), "{name}");
            }
        }
    }
    let unknown = show_value(
        &std::fs::read(conformance().join("unknown_file.sample")).unwrap(),
        false,
    );
    assert_eq!(unknown["code"], "kind_not_known");
    assert_eq!(
        unknown["message"],
        "the file is not a vendor file or a saved image"
    );
}

#[test]
fn the_limit_is_64_mib() {
    let limit = 64 * 1024 * 1024;
    for shared in [false, true] {
        let over = show_value(&vec![0u8; limit + 1], shared);
        assert_eq!(over["code"], "file_too_large");
        assert_eq!(over["message"], "the file is larger than 64 MiB");
        // exactly 64 MiB is not refused for its size
        let at = show_value(&vec![0u8; limit], shared);
        assert_ne!(at["code"], "file_too_large");
    }
}

fn forms(pattern: &[u8]) -> Vec<String> {
    const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let hex: String = pattern.iter().map(|b| format!("{b:02x}")).collect();
    let spaced: String = pattern.iter().map(|b| format!("{b:02x} ")).collect();
    let mut forms = vec![
        hex.to_uppercase(),
        hex,
        spaced.trim_end().to_owned(),
        spaced.trim_end().to_uppercase(),
        pattern
            .iter()
            .map(|b| b.to_string())
            .collect::<Vec<_>>()
            .join(","),
        pattern
            .iter()
            .map(|b| b.to_string())
            .collect::<Vec<_>>()
            .join(", "),
    ];
    // base64 at each of the three alignments
    for lead in 0..3 {
        let mut data = vec![0u8; lead];
        data.extend_from_slice(pattern);
        let mut s = String::new();
        for chunk in data.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |a, (i, b)| a | (u32::from(*b) << (16 - 8 * i)));
            for i in 0..=chunk.len() {
                s.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
            }
        }
        // the middle part is the same for any neighbour bytes: skip the characters that the lead and the end change
        let skip = (lead * 8).div_ceil(6);
        forms.push(s[skip + 1..s.len() - 1].to_owned());
    }
    forms
}

/// The position of the first hidden range of a node in the image `name`, at least 16 bytes long, from the MANIFEST of
/// the directory images.
fn hidden_range_of(name: &str) -> usize {
    let manifest: Value = serde_json::from_slice(
        &std::fs::read(conformance().join("directory").join("MANIFEST.json")).unwrap(),
    )
    .unwrap();
    manifest
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["file"] == name && e["type"] == "range" && e["place"] == "node")
        .find(|e| e["length"].as_str().unwrap().parse::<usize>().unwrap() >= PLANT_BYTES.len())
        .map(|e| e["position"].as_str().unwrap().parse().unwrap())
        .unwrap_or_else(|| panic!("{name}: no hidden range"))
}

/// The image `name` with the known pattern written into its hidden range.
fn planted_image(name: &str) -> Vec<u8> {
    let mut img = std::fs::read(conformance().join("directory").join(name)).unwrap();
    let at = hidden_range_of(name);
    img[at..at + PLANT_BYTES.len()].copy_from_slice(PLANT_BYTES);
    img
}

#[test]
fn no_planted_pattern_shows_in_any_form() {
    use hydra_pack::secret::render::{render, Audience, Options};
    for name in [
        "show_planted.sample",
        "show_secret_all.sample",
        "dir_secret_planted.sample",
        "show_tables_hidden.sample",
    ] {
        let img = planted_image(name);
        // the pattern is in the input
        assert!(img.windows(16).any(|w| w == PLANT_BYTES), "{name}");
        // the image whose channel node is hidden as a whole: the control renders it with the hidden marker off
        // (local, reveal_hidden on) and the same search finds the pattern there
        if name == "show_tables_hidden.sample" {
            let file = parse_with_key(&img, &FIXED_KEY).unwrap();
            let revealed = render(
                &file.image,
                Audience::Local,
                &Options {
                    reveal_hidden: true,
                    hide_unknown_content: true,
                },
            )
            .unwrap()
            .to_string();
            assert!(
                forms(PLANT_BYTES).iter().any(|f| revealed.contains(f)),
                "{name}: the control does not find the pattern"
            );
        }
        let sample = |n: &str| std::fs::read(conformance().join(n)).unwrap();
        let mut inputs = vec![img.clone()];
        for container in ["plain_valid.sample", "protected_valid.sample"] {
            // the protected sample opens with the key of the generator; the plain one with the fixed key
            let key: [u8; 16] = std::array::from_fn(|i| (0x11 * i + 1) as u8);
            let key = if container.starts_with("plain") {
                FIXED_KEY
            } else {
                key
            };
            let base = parse_with_key(&sample(container), &key).unwrap();
            inputs.push(build_with_image(&base, &img, &FIXED_KEY).unwrap());
        }
        for bytes in inputs {
            for shared in [false, true] {
                // the planted image is accepted, not refused; the one image of another variant is refused in both views
                let value = show_value(&bytes, shared);
                let accepted = value.get("file").is_some() && value.get("codeplug").is_some();
                assert_eq!(accepted, name != "dir_secret_planted.sample", "{name}");
                let text = value.to_string();
                for f in forms(PLANT_BYTES) {
                    assert!(!text.contains(&f), "{name}: {f}");
                }
            }
        }
    }
}

#[test]
fn an_error_holds_no_byte_of_the_input() {
    // a file that is refused: the bytes of the plant are in the input
    let mut bytes = b"NOTAFILE".to_vec();
    bytes.extend_from_slice(PLANT_BYTES);
    bytes.extend_from_slice(b"PLANTED-TEXT");
    for shared in [false, true] {
        let text = show_text(&bytes, shared);
        assert!(!text.contains("PLANTED-TEXT"));
        for f in forms(PLANT_BYTES) {
            assert!(!text.contains(&f), "{f}");
        }
    }
}

#[test]
fn the_function_takes_the_bytes_and_the_flag_shared_and_no_other_option() {
    // the crate has one function for the page, with the bytes and the flag as its only parameters
    let src = include_str!("../src/lib.rs");
    assert_eq!(src.matches("#[wasm_bindgen]").count(), 1);
    assert!(src.contains("pub fn show(bytes: &[u8], shared: bool) -> String"));
    assert!(!src.contains("Audience::Local"));
    assert!(!src.contains("reveal_hidden: true"));
    // the user names are in the product's module only
    assert!(!src.contains("HP7/HM7"));
}

/// The value of the constant `name` in the adapter source: the one text in single quotes after `const NAME =`.
fn adapter_constant(adapter: &str, name: &str) -> String {
    let at = adapter
        .find(&format!("const {name} ="))
        .unwrap_or_else(|| panic!("no constant {name}"));
    let rest = &adapter[at..];
    let start = rest.find('\'').unwrap() + 1;
    let len = rest[start..].find('\'').unwrap();
    rest[start..start + len].to_owned()
}

/// The text of `hydra show` for a value of the function.
fn text_for(bytes: &[u8], shared: bool) -> Option<String> {
    let value = show_value(bytes, shared);
    Some(hydra_cli::show::text_of(
        value.get("file")?,
        &value["codeplug"],
    ))
}

/// The quoted texts in the body of the function `name` of the adapter.
fn literals_in_function(src: &str, name: &str) -> Vec<String> {
    let at = src.find(&format!("function {name}(")).unwrap();
    let body = &src[at..];
    let end = body.find("\n}\n").unwrap();
    body[..end]
        .split('\'')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_adapter_of_the_page_has_the_texts_of_the_product() {
    let adapter = include_str!("../../app/src/adapter.ts");
    // the lines of the product's text, from the documents of all synthetic files in both views
    let (mut shared_lines, mut reasons) = (
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
    );
    for path in all_files() {
        let bytes = std::fs::read(path).unwrap();
        for shared in [false, true] {
            let Some(text) = text_for(&bytes, shared) else {
                continue;
            };
            for line in text.lines().map(str::trim) {
                if line.starts_with("shared output") {
                    shared_lines.insert(line.to_owned());
                } else if line.starts_with("tables: none") || line.starts_with("tables: left out") {
                    reasons.insert(line.to_owned());
                }
            }
        }
    }
    // the shared line of a shared document, and the three reason lines: an unknown layout, the layout with tables in the
    // shared view, and a known layout without tables
    assert_eq!(shared_lines.len(), 1, "{shared_lines:?}");
    assert_eq!(reasons.len(), 3, "{reasons:?}");
    assert_eq!(
        adapter_constant(adapter, "SHARED_LINE"),
        *shared_lines.iter().next().unwrap()
    );
    let from_adapter: std::collections::BTreeSet<String> =
        ["TABLES_NOT_KNOWN", "TABLES_LEFT_OUT", "TABLES_NONE"]
            .iter()
            .map(|n| adapter_constant(adapter, n))
            .collect();
    assert_eq!(from_adapter, reasons);
    // the private line is the stderr line of a local `show` with the flag named as the switch of the page
    assert_eq!(
        adapter_constant(adapter, "PRIVATE_LINE"),
        hydra_cli::show::LOCAL_NOTICE.replace("--shared", "the switch \"For another person\"")
    );
    // the layout names
    use hydra_pack::layout::DECLARATIONS;
    use hydra_pack::tables::has_tables;
    let with_tables: Vec<&str> = DECLARATIONS
        .iter()
        .filter(|d| has_tables(d.id))
        .map(|d| hydra_web_wasm::names::layout_name(d.id.name()))
        .collect();
    assert_eq!(with_tables.len(), 1);
    assert!(adapter.contains(&format!("'{}'", with_tables[0])));
    assert!(adapter.contains(&format!(
        "'{}'",
        hydra_web_wasm::names::layout_name("not_known")
    )));
}

#[test]
fn the_hex_key_rule_of_the_adapter_is_the_rule_of_the_product() {
    use hydra_cli::show::is_hex_key;
    let adapter = include_str!("../../app/src/adapter.ts");
    let product = include_str!("../../../product/src/show.rs");
    // the adapter's key set: keys it compares for equality and the endings it tests, read from its function
    let body = {
        let at = adapter.find("function isHexKey(").unwrap();
        let end = adapter[at..].find("\n}\n").unwrap();
        &adapter[at..at + end]
    };
    let lits = literals_in_function(adapter, "isHexKey");
    let (mut exact, mut endings) = (Vec::new(), Vec::new());
    for l in &lits {
        if body.contains(&format!("endsWith('{l}')")) {
            endings.push(l.clone());
        } else {
            exact.push(l.clone());
        }
    }
    let by_adapter =
        |k: &str| exact.iter().any(|e| e == k) || endings.iter().any(|e| k.ends_with(e.as_str()));
    // the product's own words of the rule join the probe
    let at = product.find("pub fn is_hex_key(").unwrap();
    let product_body = &product[at..at + product[at..].find("\n}\n").unwrap()];
    let mut words: Vec<String> = product_body
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    words.extend(lits.iter().cloned());
    let mut probes: Vec<String> = vec![
        String::new(),
        "name".into(),
        "text".into(),
        "value".into(),
        "label".into(),
    ];
    for w in &words {
        probes.push(w.clone());
        probes.push(format!("x{w}"));
        probes.push(format!("{w}x"));
        probes.push(format!("x{}", w.trim_start_matches('_')));
        probes.push(format!("{}{}", "node", w));
        probes.push(w.to_uppercase());
    }
    for k in &probes {
        assert_eq!(is_hex_key(k), by_adapter(k), "key {k:?}");
    }
    assert!(!words.is_empty() && is_hex_key("hex") && is_hex_key("after_terminator"));
    // the form of a hex value: the product gives `[hex, N bytes]` with N = length / 2 (rounded down)
    for (hex, n) in [("aabbcc", 3), ("abcde", 2), ("", 0)] {
        let doc = serde_json::json!({"layout": "x", "audience": "local", "probe": {"hex": hex}});
        let text = hydra_cli::show::text_of(&serde_json::json!({}), &doc);
        assert!(text.contains(&format!("[hex, {n} bytes]")), "{text}");
    }
    let at = adapter.find("isHexKey(key) ? `").unwrap() + "isHexKey(key) ? `".len();
    let template = &adapter[at..at + adapter[at..].find('`').unwrap()];
    assert_eq!(template, "[hex, ${Math.floor(v.length / 2)} bytes]");
}
