//! Tests of the command `radio-read` (capability codeplug-read). Every device is the kit's fake USB and every radio is the
//! synthetic one of the pack's tests: no test opens a real device or talks to a radio.

#[path = "../../packs/hytera/tests/support/mod.rs"]
mod support;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use hydra_cli::read::RadioRead;
use hydra_cli::PRODUCT;
use rigpack_cli::{run, run_with, Extension, RadioIo};
use rigpack_io::usb::fake::{FakeUsb, InStep};
use rigpack_io::{Clock, Interrupt, PacketOpener};
use serde_json::Value;
use support::{opcode_of, Fail, FakeRadio};

const VENDOR: u16 = 0x238B;
const MODEL: &str = "HP785-SYN-A";

struct NoWait;

impl Clock for NoWait {
    fn sleep(&mut self, _ms: u64) {}
}

/// The tests look at the temporary folder, so the tests go one after the other.
fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Out {
    code: u8,
    out: String,
    err: String,
}

fn stream(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../conformance/stream")
            .join(name),
    )
    .unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("hydra-cli-read-{}-{tag}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

struct Rig {
    fake: FakeUsb,
    opens: Rc<Cell<usize>>,
}

fn rig(radio: FakeRadio, product: u16) -> Rig {
    let fake = FakeUsb::new();
    fake.plug(VENDOR, product, 512);
    let radio = Rc::new(RefCell::new(radio));
    fake.respond_with_steps(move |out| {
        radio
            .borrow_mut()
            .respond(out)
            .into_iter()
            .map(InStep::Packet)
            .collect()
    });
    Rig {
        fake,
        opens: Rc::new(Cell::new(0)),
    }
}

fn good() -> Rig {
    rig(
        FakeRadio::with_stream(MODEL, stream("image_a.stream")),
        0x0A11,
    )
}

impl Rig {
    fn go(&self, args: &[&str], base: Option<&Path>, interrupt: Option<Box<dyn Interrupt>>) -> Out {
        let (fake, opens) = (self.fake.clone(), self.opens.clone());
        let mut io = RadioIo::system();
        io.packet = Some(Box::new(move |settings| {
            opens.set(opens.get() + 1);
            Box::new(fake.opener(settings.clone(), Box::new(NoWait))) as Box<dyn PacketOpener>
        }));
        io.clock = Box::new(NoWait);
        io.interrupt = interrupt;
        if let Some(base) = base {
            let base = base.to_path_buf();
            io.data_base = Box::new(move || Ok(base.clone()));
        }
        let mut full = vec!["hydra".to_owned()];
        full.extend(args.iter().map(|s| (*s).to_owned()));
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run_with(&PRODUCT, &full, &mut io, &mut out, &mut err);
        Out {
            code,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }

    fn count(&self, opcode: u16) -> usize {
        self.fake
            .outs()
            .iter()
            .filter(|(_, b)| opcode_of(b) == opcode)
            .count()
    }
}

/// The folders of the temporary folder that this process made for a read.
fn private_folders() -> Vec<PathBuf> {
    let prefix = format!("hydra-read-{}-", std::process::id());
    std::fs::read_dir(std::env::temp_dir())
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(&prefix)
        })
        .collect()
}

// REQ-16
#[test]
fn the_help_lists_the_three_commands_and_says_that_ctrl_c_waits() {
    let _serial = serial();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    run(
        &PRODUCT,
        &["hydra".to_owned(), "--help".to_owned()],
        &mut out,
        &mut err,
    );
    let help = String::from_utf8(out).unwrap();
    for name in ["radio-info", "show", "radio-read"] {
        assert!(help.contains(name), "{help}");
    }
    let (mut out, mut err) = (Vec::new(), Vec::new());
    run(
        &PRODUCT,
        &[
            "hydra".to_owned(),
            "radio-read".to_owned(),
            "--help".to_owned(),
        ],
        &mut out,
        &mut err,
    );
    let help = String::from_utf8(out).unwrap();
    assert!(help.contains("Ctrl-C waits for the radio"), "{help}");
    assert!(help.contains("--keep-packed") && help.contains("--allow-untested-model"));
}

// REQ-16
#[test]
fn radio_read_is_not_offered_over_mcp() {
    let _serial = serial();
    assert!(RadioRead.mcp_tier().is_none());
    assert!(RadioRead.opens_radio());
}

// REQ-15, REQ-14, REQ-19, REQ-16
#[test]
fn a_good_read_writes_the_image_and_leaves_no_packed_stream() {
    let _serial = serial();
    let dir = scratch("good");
    let out = dir.join("image.out");
    let r = good().go(
        &[
            "radio-read",
            out.to_str().unwrap(),
            "--allow-untested-model",
        ],
        None,
        None,
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(std::fs::read(&out).unwrap(), stream("image_a.image"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&out).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    for want in [
        "model: HP785-SYN-A",
        "firmware: not known",
        "family: first",
        "model status: unknown",
        "image size: 4735",
        "layout:",
        "image file:",
        "passwords, keys and the serial number",
    ] {
        assert!(r.out.contains(want), "{want}: {}", r.out);
    }
    assert!(!r.out.contains("packed stream:"));
    assert!(!r.out.to_lowercase().contains("sha256"));
    assert!(private_folders().is_empty(), "{:?}", private_folders());
    // the written file opens in show as a bare image
    let shown = {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let args = ["hydra", "show", out.to_str().unwrap(), "--json"].map(str::to_owned);
        let code = run(&PRODUCT, &args, &mut o, &mut e);
        assert_eq!(
            code,
            0,
            "{} {}",
            String::from_utf8_lossy(&e),
            String::from_utf8_lossy(&o)
        );
        serde_json::from_slice::<Value>(&o).unwrap()
    };
    assert!(shown.get("codeplug").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-15, REQ-14
#[test]
fn json_has_exactly_the_members_and_keep_packed_keeps_both_files() {
    let _serial = serial();
    let dir = scratch("keep");
    let out = dir.join("image.out");
    let r = good().go(
        &[
            "radio-read",
            out.to_str().unwrap(),
            "--allow-untested-model",
            "--json",
            "--keep-packed",
        ],
        Some(&dir),
        None,
    );
    assert_eq!(r.code, 0, "{}", r.err);
    let v: Value = serde_json::from_str(&r.out).unwrap();
    let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "family",
            "firmware",
            "image_file",
            "image_size",
            "layout",
            "model",
            "model_status",
            "packed_stream"
        ]
    );
    assert!(r.err.contains("passwords, keys and the serial number"));
    let packed = PathBuf::from(v["packed_stream"].as_str().unwrap());
    assert_eq!(std::fs::read(&packed).unwrap(), stream("image_a.stream"));
    assert!(
        packed.with_extension("json").exists()
            || std::fs::read_dir(packed.parent().unwrap()).unwrap().count() >= 2
    );
    let plain = good().go(
        &[
            "radio-read",
            dir.join("two.out").to_str().unwrap(),
            "--allow-untested-model",
            "--json",
        ],
        None,
        None,
    );
    let v: Value = serde_json::from_str(&plain.out).unwrap();
    assert!(v.get("packed_stream").is_none());
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-4, REQ-16
#[test]
fn an_existing_out_and_a_usage_error_open_no_device() {
    let _serial = serial();
    let dir = scratch("exists");
    let out = dir.join("image.out");
    std::fs::write(&out, b"keep me").unwrap();
    let rig = good();
    let r = rig.go(
        &[
            "radio-read",
            out.to_str().unwrap(),
            "--allow-untested-model",
        ],
        None,
        None,
    );
    assert_ne!(r.code, 0);
    assert_eq!(rig.opens.get(), 0);
    assert_eq!(std::fs::read(&out).unwrap(), b"keep me");
    for args in [
        vec!["radio-read"],
        vec!["radio-read", "a", "b"],
        vec!["radio-read", "a", "--other"],
    ] {
        let r = rig.go(&args, None, None);
        assert_eq!(r.code, 2, "{args:?}");
        assert_eq!(rig.opens.get(), 0);
    }
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-2, REQ-16
#[test]
fn an_untested_model_without_the_flag_is_refused_with_the_kit_style_error() {
    let _serial = serial();
    let dir = scratch("untested");
    let out = dir.join("image.out");
    let rig = good();
    let r = rig.go(&["radio-read", out.to_str().unwrap()], None, None);
    assert_eq!(r.code, 4);
    assert!(r.out.is_empty() && r.err.contains("--allow-untested-model") && r.err.contains(MODEL));
    assert!(!out.exists());
    assert_eq!(rig.count(0x01C5), 0);
    let r = rig.go(&["radio-read", out.to_str().unwrap(), "--json"], None, None);
    let v: Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["code"], "model-untested");
    assert!(private_folders().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-8, REQ-14, REQ-16
#[test]
fn a_failed_run_saves_nothing_and_exits_with_the_kits_code() {
    let _serial = serial();
    let dir = scratch("failed");
    let out = dir.join("image.out");
    let mut radio = FakeRadio::with_stream(MODEL, stream("image_a.stream"));
    radio.fail_at = Some(0x01C5);
    radio.mode = Fail::Status(2);
    let rig = rig(radio, 0x0A11);
    let r = rig.go(
        &[
            "radio-read",
            out.to_str().unwrap(),
            "--allow-untested-model",
        ],
        None,
        None,
    );
    assert_ne!(r.code, 0);
    assert!(r.out.is_empty());
    assert!(
        r.err.contains("enter") && r.err.contains("password"),
        "{}",
        r.err
    );
    assert_eq!(rig.count(0x01C6), 1);
    assert!(!out.exists());
    assert!(private_folders().is_empty());
    let r = rig.go(
        &[
            "radio-read",
            out.to_str().unwrap(),
            "--allow-untested-model",
            "--json",
        ],
        None,
        None,
    );
    let v: Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["code"], "machine-failed");
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-14
#[test]
fn a_failed_write_of_out_fails_and_a_kept_stream_is_named() {
    let _serial = serial();
    let dir = scratch("write");
    let out = dir.join("missing-folder").join("image.out");
    let r = good().go(
        &[
            "radio-read",
            out.to_str().unwrap(),
            "--allow-untested-model",
        ],
        None,
        None,
    );
    assert_eq!(r.code, 1);
    assert!(private_folders().is_empty());
    let r = good().go(
        &[
            "radio-read",
            out.to_str().unwrap(),
            "--allow-untested-model",
            "--keep-packed",
        ],
        Some(&dir),
        None,
    );
    assert_eq!(r.code, 1);
    assert!(r.err.contains("packed stream stays at"), "{}", r.err);
    assert!(!out.exists());
    let _ = std::fs::remove_dir_all(dir);
}

struct After(Rc<Cell<usize>>, usize);

impl Interrupt for After {
    fn interrupted(&mut self) -> bool {
        self.0.set(self.0.get() + 1);
        self.0.get() > self.1
    }
}

// REQ-9, REQ-14
#[test]
fn ctrl_c_ends_the_run_without_a_file() {
    let _serial = serial();
    let dir = scratch("interrupt");
    let out = dir.join("image.out");
    let mut seen = 0;
    for after in 0..12 {
        let rig = good();
        let handle: Box<dyn Interrupt> = Box::new(After(Rc::new(Cell::new(0)), after));
        let r = rig.go(
            &[
                "radio-read",
                out.to_str().unwrap(),
                "--allow-untested-model",
                "--json",
            ],
            None,
            Some(handle),
        );
        if r.code == 0 {
            std::fs::remove_file(&out).unwrap();
            continue;
        }
        seen += 1;
        let v: Value = serde_json::from_str(&r.out).unwrap();
        assert_eq!(v["code"], "interrupted", "{after}");
        assert!(!out.exists());
        assert!(rig.count(0x01C6) <= 1);
        assert_eq!(rig.count(0x01C6), rig.count(0x01C5));
    }
    assert!(seen >= 3);
    assert!(private_folders().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}
