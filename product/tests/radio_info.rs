//! Tests of the hydra program (capability product-cli). Every device is the kit's fake USB or a counter: no test
//! opens a real device or talks to a radio.

use std::cell::{Cell, RefCell};
use std::io::Read;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hydra_cli::{RadioInfo, KIT, PRODUCT};
use hydra_pack::identity::identify;
use hydra_pack::usb_settings;
use rigpack_cli::{run, run_with, Extension, Product, RadioIo};
use rigpack_io::report::exit_of_code;
use rigpack_io::usb::fake::{FakeUsb, InStep};
use rigpack_io::{Clock, PacketOpener};
use serde_json::{json, Value};

const VENDOR: u16 = 0x238B;
const FIRST: u16 = 0x0A11;

/// A clock that does not wait.
struct NoWait;

impl Clock for NoWait {
    fn sleep(&mut self, _ms: u64) {}
}

// ---- a synthetic radio on the fake USB (only what these tests need) --------------------------------------------------

fn sum_outer(packet: &[u8]) -> u16 {
    let mut data = packet.to_vec();
    data[10] = 0;
    data[11] = 0;
    let mut total: u32 = 0;
    for pair in data.chunks(2) {
        total += u32::from(pair[0]) | pair.get(1).map_or(0, |b| u32::from(*b) << 8);
    }
    while total >> 16 != 0 {
        total = (total & 0xFFFF) + (total >> 16);
    }
    !(total as u16)
}

fn sum_inner(opcode: u16, payload: &[u8]) -> u8 {
    let mut sum = 0u8;
    for b in opcode
        .to_le_bytes()
        .into_iter()
        .chain((payload.len() as u16).to_le_bytes())
        .chain(payload.iter().copied())
    {
        sum = sum.wrapping_add(b);
    }
    (!sum).wrapping_add(0x33)
}

fn packet(opcode: u8, number: u16, inner: &[u8]) -> Vec<u8> {
    let mut p = vec![0x7E, 4, 0, opcode, 0x10, 0x20];
    p.extend(number.to_be_bytes());
    p.extend(((12 + inner.len()) as u16).to_be_bytes());
    p.extend([0, 0]);
    p.extend(inner);
    let c = sum_outer(&p);
    p[10..12].copy_from_slice(&c.to_le_bytes());
    p
}

fn data_answer(opcode: u16, payload: &[u8], number: u16) -> Vec<u8> {
    let op = opcode | 0x8000;
    let mut inner = vec![0x02];
    inner.extend(op.to_le_bytes());
    inner.extend((payload.len() as u16).to_le_bytes());
    inner.extend(payload);
    inner.push(sum_inner(op, payload));
    inner.push(0x03);
    packet(0, number, &inner)
}

/// What the synthetic radio does wrong, if anything.
#[derive(Clone, Copy)]
enum Wrong {
    Nothing,
    /// No answer to the block query.
    Silent,
    /// A status error with this status byte at the model query.
    Status(u8),
}

const MODEL: &str = "SYN-MODEL-1";
const BLOCK_MARK: &[u8] = b"PLANT-BLOCK-VALUE-0123456789-ABC";
const STRING_MARK: &[u8] = b"PLANT-STRING-BODY-VALUE-QQQ-0123";
const MODEL_MARK: &[u8] = b"PLANT-MODEL-TAIL-ZZZ";

fn radio(wrong: Wrong) -> impl FnMut(&[u8]) -> Vec<InStep> {
    let mut number = 0u16;
    move |out: &[u8]| {
        if out.len() == 12 {
            number = 0;
            return vec![InStep::Packet(packet(0xFD, 0, &[]))];
        }
        number += 1;
        let opcode = u16::from_le_bytes([out[13], out[14]]);
        let index = out[17];
        let payload: Vec<u8> = match opcode {
            0x0205 => [vec![0; 8], BLOCK_MARK.to_vec()].concat(),
            0x0203 => {
                let mut p = vec![0u8; 72];
                for (i, unit) in MODEL.encode_utf16().enumerate() {
                    p[8 + 2 * i..10 + 2 * i].copy_from_slice(&unit.to_le_bytes());
                }
                p[40..40 + MODEL_MARK.len()].copy_from_slice(MODEL_MARK);
                p
            }
            _ => {
                let mut p = vec![0u8; 72];
                p[4] = index;
                p[8..8 + STRING_MARK.len()].copy_from_slice(STRING_MARK);
                p
            }
        };
        match (wrong, opcode) {
            (Wrong::Silent, 0x0205) => vec![],
            (Wrong::Status(s), 0x0203) => {
                vec![InStep::Packet(data_answer(opcode, &[s], number))]
            }
            _ => vec![InStep::Packet(data_answer(opcode, &payload, number))],
        }
    }
}

thread_local! {
    static FAKE: RefCell<Option<FakeUsb>> = const { RefCell::new(None) };
}

fn fake_open() -> Box<dyn PacketOpener> {
    FAKE.with(|f| {
        let fake = f.borrow().clone().expect("a fake is set");
        Box::new(fake.opener(usb_settings().clone(), Box::new(NoWait))) as Box<dyn PacketOpener>
    })
}

static FAKE_INFO: RadioInfo = RadioInfo::with_opener(fake_open);
static FAKE_PRODUCT: Product = Product {
    extensions: &[&FAKE_INFO],
    ..BASE
};
const BASE: Product = Product {
    name: "hydra",
    version: "0.0.0",
    about: "test",
    kit: &KIT,
    extensions: &[],
    radios: &[],
};

fn plug(wrong: Wrong) -> FakeUsb {
    let fake = FakeUsb::new();
    fake.plug(VENDOR, FIRST, 512);
    fake.respond_with_steps(radio(wrong));
    FAKE.with(|f| *f.borrow_mut() = Some(fake.clone()));
    fake
}

struct Out {
    code: u8,
    out: String,
    err: String,
}

fn go(product: &Product, args: &[&str]) -> Out {
    let mut full = vec!["hydra".to_owned()];
    full.extend(args.iter().map(|s| (*s).to_owned()));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(product, &full, &mut out, &mut err);
    Out {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

// REQ-13
#[test]
fn help_and_version_work_without_a_radio() {
    let help = go(&PRODUCT, &["--help"]);
    assert_eq!(help.code, 0);
    assert!(help.out.contains("radio-info"), "{}", help.out);
    assert!(help.out.contains("show"), "{}", help.out);
    assert!(help.out.contains("udev-rule"), "{}", help.out);
    let version = go(&PRODUCT, &["--version"]);
    assert_eq!(version.code, 0);
    assert!(version.out.starts_with("hydra "), "{}", version.out);
    assert!(version.out.contains(env!("CARGO_PKG_VERSION")));
}

// REQ-13
#[test]
fn the_binary_is_named_hydra_and_the_kit_crates_share_one_revision() {
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    assert!(manifest.contains("name = \"hydra\""));
    assert!(manifest.contains("rigpack-cli.workspace = true"));
    let root =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.toml")).unwrap();
    let revs: std::collections::BTreeSet<&str> = root
        .lines()
        .filter(|l| l.starts_with("rigpack-"))
        .filter_map(|l| l.split("rev = \"").nth(1))
        .filter_map(|r| r.split('"').next())
        .collect();
    assert_eq!(revs.len(), 1, "{revs:?}");
    assert_eq!(root.matches("rigpack-cli = {").count(), 1);
}

// REQ-14
#[test]
fn radio_info_takes_no_argument_and_a_usage_error_is_exit_2() {
    for args in [
        vec!["radio-info", "extra"],
        vec!["radio-info", "--other"],
        vec!["radio-info", "-x"],
    ] {
        let _fake = plug(Wrong::Nothing);
        let result = go(&FAKE_PRODUCT, &args);
        assert_eq!(result.code, 2, "{args:?}: {}", result.err);
        assert!(result.out.is_empty());
        assert!(_fake.outs().is_empty(), "{args:?}: a frame was sent");
    }
}

// REQ-14
#[test]
fn radio_info_is_not_offered_over_mcp() {
    assert_eq!(FAKE_INFO.mcp_tier().map(|_| ()), None);
    assert_eq!(FAKE_INFO.command().name, "radio-info");

    let (tx, rx) = channel::<Vec<u8>>();
    let shared = Shared::default();
    let client_out = shared.clone();
    let client = std::thread::spawn(move || {
        let mut seen = 0usize;
        let mut id = 0u64;
        let mut request = |method: &str, params: Value| -> Value {
            id += 1;
            let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
            tx.send([line.to_string().into_bytes(), b"\n".to_vec()].concat())
                .unwrap();
            let end = Instant::now() + Duration::from_secs(30);
            loop {
                let text = String::from_utf8(client_out.0.lock().unwrap().clone()).unwrap();
                for l in text.lines().skip(seen) {
                    seen += 1;
                    let v: Value = serde_json::from_str(l).unwrap();
                    if v["id"] == id {
                        return v;
                    }
                }
                assert!(Instant::now() < end, "no answer to {method}");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {},
                   "clientInfo": {"name": "t", "version": "0"}}),
        );
        let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        tx.send([note.to_string().into_bytes(), b"\n".to_vec()].concat())
            .unwrap();
        let tools = request("tools/list", json!({}));
        let names: Vec<String> = tools["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        drop(tx);
        names
    });
    let mut io = RadioIo::system();
    let code = rigpack_cli::mcp_with(
        &PRODUCT,
        &["hydra".to_owned(), "mcp".to_owned()],
        &mut io,
        Box::new(ChanRead {
            rx,
            cur: Vec::new(),
            pos: 0,
        }),
        Box::new(shared),
        &mut Vec::new(),
    );
    let names = client.join().unwrap();
    assert_eq!(code, 0);
    assert!(!names.is_empty());
    assert!(
        !names
            .iter()
            .any(|n| n.contains("radio-info") || n.contains("radio_info")),
        "{names:?}"
    );
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Shared {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct ChanRead {
    rx: Receiver<Vec<u8>>,
    cur: Vec<u8>,
    pos: usize,
}

impl Read for ChanRead {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.cur.len() {
            match self.rx.recv() {
                Ok(chunk) => {
                    self.cur = chunk;
                    self.pos = 0;
                }
                Err(_) => return Ok(0),
            }
        }
        let n = buf.len().min(self.cur.len() - self.pos);
        buf[..n].copy_from_slice(&self.cur[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

// REQ-2
#[test]
fn radio_info_shows_the_identity_as_five_lines() {
    let _fake = plug(Wrong::Nothing);
    let result = go(&FAKE_PRODUCT, &["radio-info"]);
    assert_eq!(result.code, 0, "{}", result.err);
    let lines: Vec<&str> = result.out.lines().collect();
    assert_eq!(lines.len(), 5, "{}", result.out);
    assert_eq!(lines[0], format!("radio: {MODEL}"));
    assert_eq!(lines[1], format!("model text: {MODEL}"));
    assert_eq!(lines[2], "series: not known");
    assert_eq!(lines[3], "firmware: not known");
    assert_eq!(lines[4], "status: not tested with hydra yet");
    assert!(result.err.is_empty());
}

// REQ-2
#[test]
fn the_json_output_is_one_object_with_five_members() {
    let _fake = plug(Wrong::Nothing);
    let result = go(&FAKE_PRODUCT, &["--json", "radio-info"]);
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.out.lines().count(), 1);
    let value: Value = serde_json::from_str(&result.out).unwrap();
    let mut members: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.as_str())
        .collect();
    members.sort_unstable();
    assert_eq!(members, ["firmware", "model", "radio", "series", "status"]);
    assert_eq!(value["radio"], MODEL);
    assert_eq!(value["model"], MODEL);
    assert_eq!(value["firmware"], Value::Null);
    assert_eq!(value["series"], Value::Null);
    assert_eq!(value["status"], "unknown");
}

// REQ-16, REQ-17
#[test]
fn an_error_goes_to_stderr_in_text_mode_and_to_stdout_as_the_kits_object_with_json() {
    let _fake = plug(Wrong::Silent);
    let text = go(&FAKE_PRODUCT, &["radio-info"]);
    assert!(text.out.is_empty(), "{}", text.out);
    assert!(text.err.contains("query_block"), "{}", text.err);
    assert_ne!(text.code, 0);

    let _fake = plug(Wrong::Silent);
    let json = go(&FAKE_PRODUCT, &["--json", "radio-info"]);
    assert!(json.err.is_empty(), "{}", json.err);
    let value: Value = serde_json::from_str(&json.out).unwrap();
    assert_eq!(value["code"], "machine-failed");
    assert!(value["detail"].as_str().unwrap().contains("query_block"));
    assert_eq!(json.code, exit_of_code("machine-failed"));
    assert_eq!(text.code, json.code);
}

// REQ-17
#[test]
fn the_exit_code_of_a_driver_error_is_the_kits_code_for_it() {
    for wrong in [Wrong::Silent, Wrong::Status(9)] {
        let fake = plug(wrong);
        let mut opener = fake.opener(usb_settings().clone(), Box::new(NoWait));
        let error = identify(&mut opener, &mut NoWait).unwrap_err();
        let _fake = plug(wrong);
        let result = go(&FAKE_PRODUCT, &["radio-info"]);
        assert_eq!(result.code, exit_of_code(error.code()));
        // the status number is not shown
        assert!(!result.err.contains('9'), "{}", result.err);
    }
    // the kit's table: a gate refusal is a refusal
    assert_eq!(exit_of_code("gate-refused"), 4);
}

// REQ-17
#[test]
fn an_identity_that_is_not_verified_or_has_no_family_exits_with_0() {
    let _fake = plug(Wrong::Nothing);
    let result = go(&FAKE_PRODUCT, &["radio-info"]);
    assert!(result.out.contains("series: not known"));
    assert!(result.out.contains("status: not tested with hydra yet"));
    assert_eq!(result.code, 0);
}

// REQ-9
#[test]
fn no_private_value_reaches_the_program_output() {
    for (wrong, args) in [
        (Wrong::Nothing, vec!["radio-info"]),
        (Wrong::Nothing, vec!["--json", "radio-info"]),
        (Wrong::Silent, vec!["radio-info"]),
        (Wrong::Silent, vec!["--json", "radio-info"]),
        (Wrong::Status(9), vec!["radio-info"]),
    ] {
        let _fake = plug(wrong);
        let result = go(&FAKE_PRODUCT, &args);
        let text = format!("{}{}", result.out, result.err);
        for marker in [BLOCK_MARK, STRING_MARK, MODEL_MARK] {
            let hex: String = marker.iter().map(|b| format!("{b:02x}")).collect();
            for form in [
                String::from_utf8_lossy(marker).to_string(),
                hex.clone(),
                hex.to_uppercase(),
            ] {
                assert!(!text.contains(&form), "{args:?}: {text}");
            }
        }
    }
    // the program has no option that shows private values
    let help = go(&FAKE_PRODUCT, &["radio-info", "--help"]);
    assert_eq!(help.code, 0);
    for word in ["private", "capture", "wire", "raw", "hex"] {
        assert!(
            !help.out.to_lowercase().contains(word),
            "{word}: {}",
            help.out
        );
    }
}

// REQ-12
#[test]
fn a_refusal_of_the_opener_goes_to_stderr_with_a_non_zero_exit() {
    type Setup = Box<dyn Fn(&FakeUsb)>;
    let cases: Vec<(&str, Setup)> = vec![
        ("no device", Box::new(|_| {})),
        (
            "two devices",
            Box::new(|f| {
                f.plug(VENDOR, FIRST, 512);
                f.plug(VENDOR, FIRST, 512);
            }),
        ),
        (
            "unlisted product",
            Box::new(|f| {
                f.plug(VENDOR, 0x0A21, 512);
            }),
        ),
        (
            "loader mode",
            Box::new(|f| {
                f.plug(0x8765, 0x1234, 512);
            }),
        ),
        (
            "layout mismatch",
            Box::new(|f| {
                f.plug_with_layout(
                    VENDOR,
                    FIRST,
                    512,
                    vec![rigpack_io::usb::InterfaceLayout {
                        number: 0,
                        endpoints: vec![],
                    }],
                );
            }),
        ),
    ];
    for (name, setup) in cases {
        let fake = FakeUsb::new();
        setup(&fake);
        FAKE.with(|f| *f.borrow_mut() = Some(fake.clone()));
        let text = go(&FAKE_PRODUCT, &["radio-info"]);
        assert!(text.out.is_empty(), "{name}");
        assert!(!text.err.is_empty(), "{name}");
        assert_ne!(text.code, 0, "{name}");
        assert!(fake.outs().is_empty(), "{name}: a frame was sent");
        let json = go(&FAKE_PRODUCT, &["--json", "radio-info"]);
        let value: Value = serde_json::from_str(&json.out).unwrap();
        assert!(value["code"].is_string(), "{name}: {}", json.out);
        assert_ne!(json.code, 0);
    }
}

// REQ-15
#[test]
fn the_built_in_radio_commands_refuse_before_they_open_a_device() {
    let opens = Rc::new(Cell::new(0usize));
    for args in [
        vec!["identify"],
        vec!["read"],
        vec!["write", "--live"],
        vec!["restore"],
        vec!["identify", "--pack", "hydra.hytera"],
        vec![
            "report",
            "--radio",
            "hydra.hytera",
            "--out",
            "no-such-dir/report.out",
        ],
    ] {
        let mut io = RadioIo::system();
        let counter = opens.clone();
        io.packet = Some(Box::new(move |_| {
            counter.set(counter.get() + 1);
            Box::new(FakeUsb::new().opener(usb_settings().clone(), Box::new(NoWait)))
                as Box<dyn PacketOpener>
        }));
        let counter = opens.clone();
        io.stream = Box::new(move |_, _, _| {
            counter.set(counter.get() + 1);
            panic!("a serial line was opened")
        });
        let mut full = vec!["hydra".to_owned()];
        full.extend(args.iter().map(|s| (*s).to_owned()));
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run_with(&PRODUCT, &full, &mut io, &mut out, &mut err);
        assert_ne!(code, 0, "{args:?}");
        assert_eq!(opens.get(), 0, "{args:?}: a device was opened");
    }
}

// REQ-15
#[test]
fn the_kit_holds_no_pack_so_no_file_command_decodes_an_image() {
    assert!(KIT.packs().is_empty());
    assert!(PRODUCT.radios.is_empty());
    let result = go(&PRODUCT, &["detect", "no-such-file"]);
    assert_ne!(result.code, 0);
}

/// Banned phrases of the user output (REQ-5).
const BANNED: [&str; 5] = [
    "first family",
    "older family",
    "first_family",
    "older_family",
    "older_variant",
];

// REQ-5, REQ-6
#[test]
fn the_help_and_the_output_use_the_user_words() {
    let help = go(&PRODUCT, &["radio-info", "--help"]);
    assert_eq!(help.code, 0);
    assert!(
        help.out.contains(
            "Show the connected radio: name, model text, series, firmware and status (read-only)"
        ),
        "{}",
        help.out
    );
    let program = go(&PRODUCT, &["--help"]);
    for text in [&help.out, &program.out] {
        let lower = text.to_lowercase();
        for banned in BANNED {
            assert!(!lower.contains(banned), "{banned}: {text}");
        }
    }
    assert!(!help.out.to_lowercase().contains("frame"), "{}", help.out);
    let _fake = plug(Wrong::Nothing);
    for args in [vec!["radio-info"], vec!["--json", "radio-info"]] {
        let result = go(&FAKE_PRODUCT, &args);
        for banned in BANNED {
            assert!(!result.out.contains(banned), "{banned}: {}", result.out);
        }
        assert!(!result.out.lines().any(|l| l.ends_with(": first")));
    }
}

// REQ-7, REQ-8, REQ-10, REQ-11, REQ-14
#[test]
fn the_errors_of_a_user_have_a_message_and_a_detail() {
    type Setup = Box<dyn Fn(&FakeUsb)>;
    let cases: Vec<(&str, Setup, &str, &str, &str)> = vec![
        (
            "no device",
            Box::new(|_| {}),
            "No supported Hytera radio found. Switch the radio on and connect it by USB.",
            "io",
            "238b",
        ),
        (
            "held",
            Box::new(|f| {
                f.plug(VENDOR, FIRST, 512);
                f.hold_interface(2);
            }),
            "The radio is in use by another program. Close the other program and try again.",
            "io",
            "held",
        ),
        (
            "denied open",
            Box::new(|f| {
                f.plug(VENDOR, FIRST, 512);
                f.deny_open(true);
            }),
            "hydra has no permission to use the USB device of the radio. Give your user access to the device (on Linux with a device permission rule) and try again. Run `hydra udev-rule` for the rule that gives your user access.",
            "io",
            "permission",
        ),
        (
            "denied claim",
            Box::new(|f| {
                f.plug(VENDOR, FIRST, 512);
                f.deny_claim(true);
            }),
            "hydra has no permission to use the USB device of the radio. Give your user access to the device (on Linux with a device permission rule) and try again. Run `hydra udev-rule` for the rule that gives your user access.",
            "io",
            "permission",
        ),
    ];
    for (name, setup, message, code, detail_has) in cases {
        let fake = FakeUsb::new();
        setup(&fake);
        FAKE.with(|f| *f.borrow_mut() = Some(fake.clone()));
        let text = go(&FAKE_PRODUCT, &["radio-info"]);
        assert!(text.out.is_empty(), "{name}");
        let lines: Vec<&str> = text.err.lines().collect();
        assert_eq!(
            lines[0],
            format!("error: {message}"),
            "{name}: {}",
            text.err
        );
        assert!(lines[1].starts_with("detail: "), "{name}: {}", text.err);
        assert!(lines[1].contains(detail_has), "{name}: {}", text.err);
        assert!(fake.outs().is_empty(), "{name}: a frame was sent");
        let json = go(&FAKE_PRODUCT, &["--json", "radio-info"]);
        let value: Value = serde_json::from_str(&json.out).unwrap();
        assert_eq!(value["code"], code, "{name}");
        assert_eq!(value["message"], message, "{name}");
        assert!(
            value["detail"].as_str().unwrap().contains(detail_has),
            "{name}"
        );
        assert_eq!(json.code, text.code, "{name}");
        assert_eq!(json.code, exit_of_code(code), "{name}");
        for banned in BANNED {
            assert!(
                !text.err.contains(banned) && !json.out.contains(banned),
                "{name}"
            );
        }
    }
}

// REQ-11
#[test]
fn a_radio_that_does_not_answer_gives_the_message_and_keeps_the_code() {
    let _fake = plug(Wrong::Silent);
    let text = go(&FAKE_PRODUCT, &["radio-info"]);
    assert!(text.out.is_empty());
    assert!(
        text.err.starts_with("error: The radio did not answer. Check that the radio is switched on and that the USB cable is connected, then try again.\ndetail: "),
        "{}",
        text.err
    );
    assert!(text.err.contains("query_block"), "{}", text.err);
    let _fake = plug(Wrong::Silent);
    let json = go(&FAKE_PRODUCT, &["--json", "radio-info"]);
    let value: Value = serde_json::from_str(&json.out).unwrap();
    assert_eq!(value["code"], "machine-failed");
    assert!(value["message"]
        .as_str()
        .unwrap()
        .starts_with("The radio did not answer."));
    assert!(value["detail"].as_str().unwrap().contains("query_block"));
    assert_eq!(json.code, exit_of_code("machine-failed"));
}

// REQ-7
#[test]
fn an_error_without_a_user_message_keeps_its_output() {
    let _fake = plug(Wrong::Status(9));
    let text = go(&FAKE_PRODUCT, &["radio-info"]);
    assert!(text.err.starts_with("error: "), "{}", text.err);
    assert!(!text.err.contains("detail:"), "{}", text.err);
    let _fake = plug(Wrong::Status(9));
    let json = go(&FAKE_PRODUCT, &["--json", "radio-info"]);
    let value: Value = serde_json::from_str(&json.out).unwrap();
    assert!(value.get("detail").is_none(), "{}", json.out);
}

// REQ-1
#[test]
fn a_bare_call_prints_the_help_and_opens_no_device() {
    let fake = FakeUsb::new();
    fake.plug(VENDOR, FIRST, 512);
    FAKE.with(|f| *f.borrow_mut() = Some(fake.clone()));
    let help = go(&FAKE_PRODUCT, &["--help"]);
    let args = vec!["hydra".to_owned()];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = hydra_cli::bare_call_help(&FAKE_PRODUCT, &args, &mut out, &mut err);
    assert_eq!(code, Some(0));
    assert_eq!(String::from_utf8(out).unwrap(), help.out);
    assert!(err.is_empty());
    assert!(fake.outs().is_empty());
    // Every other call is left to the kit.
    for other in [vec!["hydra", "--json"], vec!["hydra", "no-such-command"]] {
        let args: Vec<String> = other.iter().map(|s| (*s).to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            hydra_cli::bare_call_help(&FAKE_PRODUCT, &args, &mut out, &mut err),
            None
        );
    }
}

// REQ-2
#[test]
fn an_unknown_command_and_a_call_with_only_an_option_stay_usage_errors() {
    let unknown = go(&PRODUCT, &["no-such-command"]);
    assert_eq!(unknown.code, 2);
    assert!(unknown.out.is_empty());
    let only_option = go(&PRODUCT, &["--json"]);
    assert_eq!(only_option.code, 2);
}

// REQ-3
#[test]
fn several_radios_give_the_message_and_keep_the_kits_text_code_and_exit() {
    let message = "Several supported Hytera radios are connected. Connect only one radio and try again. Nothing was read.";
    let fake = FakeUsb::new();
    fake.plug(VENDOR, FIRST, 512);
    fake.plug(VENDOR, FIRST, 512);
    FAKE.with(|f| *f.borrow_mut() = Some(fake.clone()));
    let text = go(&FAKE_PRODUCT, &["radio-info"]);
    assert!(text.out.is_empty());
    let lines: Vec<&str> = text.err.lines().collect();
    assert_eq!(lines[0], format!("error: {message}"));
    assert!(
        lines[1].starts_with("detail: io: device-ambiguous:"),
        "{}",
        text.err
    );
    let json = go(&FAKE_PRODUCT, &["--json", "radio-info"]);
    let value: Value = serde_json::from_str(&json.out).unwrap();
    assert_eq!(value["message"], message);
    assert!(value["detail"]
        .as_str()
        .unwrap()
        .contains("device-ambiguous:"));
    assert_eq!(json.code, exit_of_code(value["code"].as_str().unwrap()));
    assert_eq!(text.code, json.code);
    assert!(fake.outs().is_empty());
}
