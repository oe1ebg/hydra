//! Tests of the command `udev-rule` (capability product-cli, H13.26 to H13.30). No test opens a real device: the fake
//! USB records every call.

use std::collections::BTreeSet;

use hydra_cli::udev::{RULE_NAME, RULE_TEXT};
use hydra_cli::{KIT, PRODUCT};
use hydra_pack::usb_settings;
use rigpack_cli::{run, run_with, Extension, RadioIo};
use rigpack_io::usb::fake::FakeUsb;
use rigpack_io::{Clock, PacketOpener};
use serde_json::Value;

struct NoWait;

impl Clock for NoWait {
    fn sleep(&mut self, _ms: u64) {}
}

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

fn rule_file() -> String {
    std::fs::read_to_string(format!("{ROOT}/packaging/linux/{RULE_NAME}")).unwrap()
}

struct Out {
    code: u8,
    out: String,
    err: String,
}

/// Run with an opener that counts every open and a fake USB that records the transfers.
fn go(args: &[&str]) -> (Out, FakeUsb, usize) {
    let fake = FakeUsb::new();
    fake.plug(0x238B, 0x0A11, 512);
    let opens = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let mut io = RadioIo::system();
    let counter = opens.clone();
    let shared = fake.clone();
    io.packet = Some(Box::new(move |_| {
        counter.set(counter.get() + 1);
        Box::new(shared.opener(usb_settings().clone(), Box::new(NoWait))) as Box<dyn PacketOpener>
    }));
    let mut full = vec!["hydra".to_owned()];
    full.extend(args.iter().map(|s| (*s).to_owned()));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_with(&PRODUCT, &full, &mut io, &mut out, &mut err);
    let result = Out {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    };
    (result, fake, opens.get())
}

fn rule_lines() -> Vec<String> {
    RULE_TEXT
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(str::to_owned)
        .collect()
}

fn values_of(line: &str, key: &str) -> Vec<String> {
    let prefix = format!("{key}==\"");
    line.split(", ")
        .filter_map(|part| part.strip_prefix(&prefix))
        .map(|rest| rest.trim_end_matches('"').to_owned())
        .collect()
}

// REQ-1
#[test]
fn the_help_uses_the_user_words_and_the_command_is_not_offered_over_mcp() {
    let help = run_help(&["udev-rule", "--help"]);
    assert_eq!(help.code, 0, "{}", help.err);
    assert!(
        help.out.contains("Print the Linux device permission rule that gives your user access to the radio (prints only; writes no file)"),
        "{}",
        help.out
    );
    let lower = help.out.to_lowercase();
    for banned in [
        "first family",
        "older family",
        "first_family",
        "older_family",
        "older_variant",
        "frame",
    ] {
        assert!(!lower.contains(banned), "{banned}: {}", help.out);
    }
    assert_eq!(hydra_cli::udev::UdevRule.mcp_tier().map(|_| ()), None);
    assert_eq!(hydra_cli::udev::UdevRule.command().name, "udev-rule");
}

fn run_help(args: &[&str]) -> Out {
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

// REQ-2, REQ-3, REQ-10
#[test]
fn the_text_output_is_the_rule_file_and_no_device_is_touched() {
    let (result, fake, opens) = go(&["udev-rule"]);
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.out, rule_file());
    assert_eq!(result.out, RULE_TEXT);
    assert!(result.err.is_empty(), "{}", result.err);
    assert_eq!(opens, 0);
    assert!(fake.outs().is_empty());
}

// REQ-2, REQ-5
#[test]
fn the_json_output_is_one_object_with_name_and_text() {
    let (result, fake, opens) = go(&["--json", "udev-rule"]);
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.out.lines().count(), 1);
    let value: Value = serde_json::from_str(&result.out).unwrap();
    let mut members: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    members.sort_unstable();
    assert_eq!(members, ["name", "text"]);
    assert_eq!(value["name"], RULE_NAME);
    assert_eq!(value["text"], rule_file());
    assert_eq!(opens, 0);
    assert!(fake.outs().is_empty());
}

// REQ-2
#[test]
fn an_extra_argument_or_option_is_a_usage_error() {
    for args in [vec!["udev-rule", "extra"], vec!["udev-rule", "--other"]] {
        let (result, fake, opens) = go(&args);
        assert_eq!(result.code, 2, "{args:?}: {}", result.err);
        assert!(result.out.is_empty(), "{args:?}");
        assert_eq!(opens, 0, "{args:?}");
        assert!(fake.outs().is_empty(), "{args:?}");
    }
}

// REQ-2
#[test]
fn the_command_writes_no_file() {
    let before: BTreeSet<_> = std::fs::read_dir(".")
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let _ = go(&["udev-rule"]);
    let _ = go(&["--json", "udev-rule"]);
    let after: BTreeSet<_> = std::fs::read_dir(".")
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(before, after);
}

// REQ-3
#[test]
fn the_product_source_holds_the_rule_only_through_the_embed() {
    let src = std::fs::read_to_string(format!("{ROOT}/product/src/udev.rs")).unwrap();
    assert!(src.contains("include_str!(\"../../packaging/linux/70-hydra.rules\")"));
    assert!(!src.contains("uaccess\"\n") && src.matches("uaccess").count() == 0);
    assert!(!src.contains("idVendor"));
    let _ = &KIT;
}

// REQ-4
#[test]
fn the_rule_holds_exactly_the_ids_of_the_pack_declaration() {
    let settings = usb_settings();
    let vendor = format!("{:04x}", settings.device.vendor_id);
    let products: BTreeSet<String> = settings
        .table()
        .iter()
        .map(|row| format!("{:04x}", row.product_id))
        .collect();
    let lines = rule_lines();
    let mut found_vendors = BTreeSet::new();
    let mut found_products = Vec::new();
    for line in &lines {
        assert!(line.contains("SUBSYSTEM==\"usb\""), "{line}");
        assert!(line.contains("ENV{DEVTYPE}==\"usb_device\""), "{line}");
        assert!(line.contains("TAG+=\"uaccess\""), "{line}");
        for key in ["GROUP", "MODE", "OWNER", "RUN"] {
            assert!(!line.contains(key), "{key}: {line}");
        }
        found_vendors.extend(values_of(line, "ATTR{idVendor}"));
        found_products.extend(values_of(line, "ATTR{idProduct}"));
    }
    assert_eq!(found_vendors, BTreeSet::from([vendor]));
    assert_eq!(found_products.len(), lines.len(), "one line for each id");
    assert_eq!(
        found_products.iter().cloned().collect::<BTreeSet<_>>(),
        products
    );
    assert_eq!(found_products.len(), products.len(), "no id twice");
    // the firmware-loader ids and the unlisted product id are not in the rule
    let lower = RULE_TEXT.to_lowercase();
    assert!(!lower.contains("8765") && !lower.contains("1234"));
    assert!(!lower.contains("0a21"));
}

// REQ-5
#[test]
fn the_file_name_sorts_before_the_late_seat_rules() {
    assert!(RULE_NAME.ends_with(".rules"));
    assert!(RULE_NAME < "73-seat-late.rules");
    let number: u32 = RULE_NAME.split('-').next().unwrap().parse().unwrap();
    assert!(number <= 70, "{RULE_NAME}");
    assert!(std::path::Path::new(&format!("{ROOT}/packaging/linux/{RULE_NAME}")).is_file());
}

// REQ-8
#[test]
fn the_readme_has_the_linux_steps_in_order() {
    let readme = std::fs::read_to_string(format!("{ROOT}/README.md")).unwrap();
    let steps = [
        "hydra udev-rule",
        "/etc/udev/rules.d/",
        "sudo udevadm control --reload-rules",
        "sudo udevadm trigger",
        "hydra radio-info",
    ];
    let start = readme.find("## Linux").expect("a Linux section");
    let section = &readme[start..];
    let mut at = 0;
    for step in steps {
        let found = section[at..].find(step).unwrap_or_else(|| panic!("{step}"));
        at += found;
    }
    assert!(section.contains(RULE_NAME));
    assert!(section.contains("keep the file name"));
    assert!(section
        .contains("tested on Linux (Debian 13, x86_64) with one HM785, product id 0x0A11. Product id 0x0A12 is not tested."));
    let lower = readme.to_lowercase();
    for banned in [
        "first family",
        "older family",
        "first_family",
        "older_family",
    ] {
        assert!(!lower.contains(banned));
    }
}

// REQ-9
#[test]
fn the_dist_configuration_includes_the_rule_file() {
    let dist = std::fs::read_to_string(format!("{ROOT}/dist-workspace.toml")).unwrap();
    let include = dist
        .lines()
        .find(|l| l.trim_start().starts_with("include"))
        .unwrap_or_default();
    assert!(
        include.contains(&format!("\"packaging/linux/{RULE_NAME}\"")),
        "{dist}"
    );
}
