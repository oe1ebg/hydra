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

type OnOpen = Rc<RefCell<Option<Box<dyn FnMut(usize)>>>>;

struct Rig {
    fake: FakeUsb,
    opens: Rc<Cell<usize>>,
    /// Called with the number of the open, at every open of a device, before the opener is made.
    on_open: OnOpen,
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
        on_open: Rc::new(RefCell::new(None)),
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
        let (fake, opens, on_open) = (self.fake.clone(), self.opens.clone(), self.on_open.clone());
        let mut io = RadioIo::system();
        io.packet = Some(Box::new(move |settings| {
            opens.set(opens.get() + 1);
            if let Some(hook) = on_open.borrow_mut().as_mut() {
                hook(opens.get());
            }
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
fn the_help_lists_the_four_commands_and_says_that_ctrl_c_waits() {
    let _serial = serial();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    run(
        &PRODUCT,
        &["hydra".to_owned(), "--help".to_owned()],
        &mut out,
        &mut err,
    );
    let help = String::from_utf8(out).unwrap();
    for name in ["radio-info", "show", "radio-read", "udev-rule"] {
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
    let lines: Vec<&str> = r.out.lines().collect();
    assert_eq!(
        lines[..6],
        [
            "radio: Hytera HP785",
            "model text: HP785-SYN-A",
            "series: HP7/HM7",
            "firmware: not known",
            "status: not tested with hydra yet",
            "size: 0.0 MB (4735 bytes)",
        ]
    );
    assert_eq!(lines[6], format!("saved to: {}", out.display()));
    assert_eq!(
        lines[7],
        "note: this file can hold passwords, keys and the serial number: keep it private"
    );
    assert_eq!(lines.len(), 8, "{}", r.out);
    assert!(!r.out.contains("packed stream"));
    assert!(!r.out.contains("layout"));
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
            "firmware",
            "image_file",
            "image_size",
            "layout",
            "model",
            "packed_stream",
            "radio",
            "series",
            "status"
        ]
    );
    assert_eq!(v["layout"], "HP7/HM7");
    assert_eq!(v["series"], "HP7/HM7");
    assert_eq!(v["status"], "unknown");
    assert!(r
        .err
        .contains("these files can hold passwords, keys and the serial number: keep them private"));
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
    assert!(
        plain.err.contains("note: this file can hold passwords"),
        "{}",
        plain.err
    );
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
    assert_eq!(r.code, 1);
    assert!(r.out.is_empty());
    assert_eq!(
        elines(&r.err).next().unwrap(),
        format!(
            "error: The file {} exists already. hydra never overwrites a file. Give the name of a new file.",
            out.display()
        )
    );
    assert_eq!(
        elines(&r.err).nth(1).unwrap(),
        format!("detail: {} exists; it is not overwritten", out.display())
    );
    let j = rig.go(&["radio-read", out.to_str().unwrap(), "--json"], None, None);
    let v: Value = serde_json::from_str(&j.out).unwrap();
    assert_eq!(v["code"], "out-exists");
    assert!(v["message"].as_str().unwrap().starts_with("The file "));
    assert!(v["detail"]
        .as_str()
        .unwrap()
        .ends_with("it is not overwritten"));
    assert_eq!(j.code, 1);
    assert_eq!(rig.opens.get(), 0);
    assert_eq!(std::fs::read(&out).unwrap(), b"keep me");
    for args in [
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
    assert!(r.out.is_empty());
    assert_eq!(
        elines(&r.err).next().unwrap(),
        format!("error: The model {MODEL} is not tested with hydra yet. To read it anyway, repeat the command with --allow-untested-model.")
    );
    assert!(
        elines(&r.err).nth(1).unwrap().starts_with("detail: "),
        "{}",
        r.err
    );
    assert!(!out.exists());
    assert_eq!(rig.count(0x01C5), 0);
    let r = rig.go(&["radio-read", out.to_str().unwrap(), "--json"], None, None);
    let v: Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["code"], "model-untested");
    assert!(v["message"].as_str().unwrap().starts_with("The model "));
    assert!(v["detail"].is_string());
    assert!(private_folders().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-3
#[test]
fn the_verified_models_are_read_without_the_flag_and_a_changed_text_is_not() {
    let _serial = serial();
    let dir = scratch("verified");
    let out = dir.join("image.out");
    let listed = [
        ("HP785-000G0000-MB00DC-Uv-0-G", "image_listed"),
        ("HM785-000G000D-0B00DC-Uv-H-K", "image_listed_2"),
    ];
    for (model, name) in listed {
        let rig = rig(
            FakeRadio::with_stream(model, stream(&format!("{name}.stream"))),
            0x0A11,
        );
        let r = rig.go(&["radio-read", out.to_str().unwrap()], None, None);
        assert_eq!(r.code, 0, "{model}: {}", r.err);
        assert_eq!(
            std::fs::read(&out).unwrap(),
            std::fs::read(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("../conformance/stream/{name}.image")),
            )
            .unwrap()
        );
        let _ = std::fs::remove_file(&out);
        // the same text changed in its last character: refused without the flag, before the enter frame
        let other = format!("{}X", &model[..model.len() - 1]);
        let rig = rig_with_stream(&other, name);
        let r = rig.go(&["radio-read", out.to_str().unwrap()], None, None);
        assert_eq!(r.code, 4, "{other}");
        assert!(r.err.contains("--allow-untested-model") && r.err.contains(&other));
        assert!(!out.exists());
    }
    let _ = std::fs::remove_dir_all(dir);
}

fn rig_with(model: &str) -> Rig {
    rig_with_stream(model, "image_listed")
}

fn rig_with_stream(model: &str, name: &str) -> Rig {
    rig(
        FakeRadio::with_stream(model, stream(&format!("{name}.stream"))),
        0x0A11,
    )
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
    assert!(!r.err.contains("detail:"), "{}", r.err);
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
        // REQ-9: the message depends on what became of the leave frame
        let message = v["message"].as_str().unwrap();
        let tail = match v.get("leave").and_then(Value::as_str) {
            None | Some("answered") => "The radio can be used normally.",
            Some(_) => "Switch the radio off and on before you use it again.",
        };
        assert_eq!(
            message,
            format!("The read was stopped. No file was saved. {tail}")
        );
        assert!(
            v["detail"].as_str().unwrap().starts_with("interrupted"),
            "{v}"
        );
        assert!(!out.exists());
        assert!(rig.count(0x01C6) <= 1);
        assert_eq!(rig.count(0x01C6), rig.count(0x01C5));
    }
    assert!(seen >= 3);
    assert!(private_folders().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

/// The entries of a folder, by name.
fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn args<'a>(out: &'a Path, extra: &[&'a str]) -> Vec<&'a str> {
    let mut v = vec![
        "radio-read",
        out.to_str().unwrap(),
        "--allow-untested-model",
    ];
    v.extend_from_slice(extra);
    v
}

// REQ-7 (H6.15)
#[test]
fn a_parent_folder_that_is_missing_or_a_file_opens_no_device() {
    let _serial = serial();
    let dir = scratch("parent");
    let before = entries(&dir);
    let rig = good();
    // a missing parent folder
    let out = dir.join("missing").join("image.out");
    let r = rig.go(&args(&out, &[]), None, None);
    assert_eq!(r.code, 1, "{}", r.err);
    assert!(r.err.contains("does not exist"), "{}", r.err);
    assert_eq!(rig.opens.get(), 0);
    // a parent that is a file
    let file = dir.join("a-file");
    std::fs::write(&file, b"x").unwrap();
    let out = file.join("image.out");
    let r = rig.go(&args(&out, &[]), None, None);
    assert_eq!(r.code, 1, "{}", r.err);
    assert!(r.err.contains("is not a folder"), "{}", r.err);
    assert_eq!(rig.opens.get(), 0);
    std::fs::remove_file(&file).unwrap();
    assert_eq!(entries(&dir), before, "the checks leave no entry behind");
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-7 (H6.15)
#[cfg(unix)]
#[test]
fn a_parent_folder_that_cannot_take_a_new_file_opens_no_device() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = serial();
    let dir = scratch("parent-ro");
    let ro = dir.join("ro");
    std::fs::create_dir(&ro).unwrap();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
    if std::fs::File::create(ro.join("probe")).is_ok() {
        // the user can write anywhere (a superuser): the case cannot be made
        std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(dir);
        return;
    }
    let rig = good();
    let out = ro.join("image.out");
    let r = rig.go(&args(&out, &[]), None, None);
    assert_eq!(r.code, 1, "{}", r.err);
    assert!(r.err.contains("cannot take a new file"), "{}", r.err);
    assert_eq!(rig.opens.get(), 0);
    assert!(entries(&ro).is_empty());
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-12, REQ-16 (H6.15, H6.12): a file that appears at OUT during the run keeps its bytes, and the run fails.
#[test]
fn a_file_that_appears_at_out_during_the_run_is_kept_and_the_run_fails() {
    let _serial = serial();
    let dir = scratch("appears");
    let out = dir.join("image.out");
    for keep in [false, true] {
        let _ = std::fs::remove_file(&out);
        let rig = good();
        let path = out.clone();
        *rig.on_open.borrow_mut() = Some(Box::new(move |n| {
            if n == 2 {
                std::fs::write(&path, b"another process").unwrap();
            }
        }));
        let extra: &[&str] = if keep { &["--keep-packed"] } else { &[] };
        let r = rig.go(&args(&out, extra), Some(&dir), None);
        assert_eq!(r.code, 1, "{}", r.err);
        assert_eq!(std::fs::read(&out).unwrap(), b"another process");
        assert!(r.err.contains("cannot be written"), "{}", r.err);
        // the error names the kept stream only with the flag
        assert_eq!(
            r.err.contains("the packed stream stays at"),
            keep,
            "{}",
            r.err
        );
        assert!(private_folders().is_empty());
    }
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-16 (H6.12): an image that fails its checks names the kept stream only with the flag.
#[test]
fn an_image_error_names_the_kept_stream_only_with_the_flag() {
    let _serial = serial();
    let dir = scratch("image-error");
    for keep in [false, true] {
        let out = dir.join("image.out");
        let rig = rig(
            FakeRadio::with_stream(MODEL, stream("image_table.stream")),
            0x0A11,
        );
        let extra: &[&str] = if keep { &["--keep-packed"] } else { &[] };
        let r = rig.go(&args(&out, extra), Some(&dir), None);
        assert_eq!(r.code, 1, "{}", r.err);
        assert!(r.err.contains("module table"), "{}", r.err);
        assert_eq!(
            r.err.contains("the packed stream stays at"),
            keep,
            "{}",
            r.err
        );
        assert!(!out.exists());
    }
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-15 (H6.11)
#[test]
fn a_stream_length_field_that_differs_gives_a_warning_on_stderr_and_a_good_read() {
    let _serial = serial();
    let dir = scratch("length-field");
    let out = dir.join("image.out");
    let mut bytes = stream("image_a.stream");
    bytes[9] ^= 1;
    let rig = rig(FakeRadio::with_stream(MODEL, bytes), 0x0A11);
    let r = rig.go(&args(&out, &[]), None, None);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(out.exists());
    assert!(r.err.contains("the stream length field"), "{}", r.err);
    assert!(!r.out.contains("length field"), "{}", r.out);
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-13 (H6.14)
#[cfg(unix)]
#[test]
fn the_private_folder_has_mode_0700_while_the_driver_runs() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = serial();
    let dir = scratch("private-mode");
    let out = dir.join("image.out");
    let rig = good();
    let seen: Rc<RefCell<Vec<u32>>> = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    *rig.on_open.borrow_mut() = Some(Box::new(move |_| {
        for folder in private_folders() {
            log.borrow_mut()
                .push(std::fs::metadata(folder).unwrap().permissions().mode() & 0o777);
        }
    }));
    let r = rig.go(&args(&out, &[]), None, None);
    assert_eq!(r.code, 0, "{}", r.err);
    let seen = seen.borrow();
    assert!(seen.len() >= 2, "the folder is there at each open");
    assert!(
        seen.iter().all(|m| *m == 0o700),
        "{:?}",
        seen.iter().map(|m| format!("{m:o}")).collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The backup folder of the product under `base`: the folder that a run with `--keep-packed` uses.
fn kept_dir(base: &Path) -> PathBuf {
    rigpack_io::backup_dir::default_backup_dir(
        rigpack_io::backup_dir::Os::current(),
        "hydra",
        base.to_str().unwrap(),
    )
    .map(PathBuf::from)
    .unwrap()
}

// REQ-9 (H6.14)
#[cfg(unix)]
#[test]
fn the_kept_files_have_mode_0600_also_in_a_backup_folder_that_existed_before() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = serial();
    let dir = scratch("kept-mode");
    let folder = kept_dir(&dir);
    std::fs::create_dir_all(&folder).unwrap();
    // a folder that other users cannot read: no warning
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    let r = good().go(
        &args(&dir.join("one.out"), &["--keep-packed"]),
        Some(&dir),
        None,
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(!r.err.contains("can be read by other users"), "{}", r.err);
    // a folder with mode 0755: a warning that names it, and the kept files are still 0600
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    let r = good().go(
        &args(&dir.join("two.out"), &["--keep-packed"]),
        Some(&dir),
        None,
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(
        r.err.contains("can be read by other users")
            && r.err.contains(&folder.display().to_string()),
        "{}",
        r.err
    );
    let kept = entries(&folder);
    assert!(!kept.is_empty());
    for name in kept {
        let mode = std::fs::metadata(folder.join(&name))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "{name}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-9 (H6.14)
#[cfg(unix)]
#[test]
fn after_an_image_error_the_kept_stream_has_mode_0600_and_the_error_names_it() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = serial();
    let dir = scratch("kept-error");
    let folder = kept_dir(&dir);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    let rig = rig(
        FakeRadio::with_stream(MODEL, stream("image_table.stream")),
        0x0A11,
    );
    let r = rig.go(
        &args(&dir.join("image.out"), &["--keep-packed"]),
        Some(&dir),
        None,
    );
    assert_eq!(r.code, 1, "{}", r.err);
    let names = entries(&folder);
    assert!(!names.is_empty());
    for name in &names {
        let path = folder.join(name);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{name}");
        if std::fs::read(&path).ok().as_deref() == Some(stream("image_table.stream").as_slice()) {
            assert!(r.err.contains(&path.display().to_string()), "{}", r.err);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-17 (H6.14)
#[cfg(unix)]
#[test]
fn a_private_folder_that_cannot_be_removed_gives_a_warning_that_names_it_and_out_stays() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = serial();
    let dir = scratch("no-remove");
    let out = dir.join("image.out");
    let probe = dir.join("probe");
    std::fs::create_dir(&probe).unwrap();
    std::fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o000)).unwrap();
    let superuser = std::fs::read_dir(&probe).is_ok();
    std::fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o700)).unwrap();
    if superuser {
        let _ = std::fs::remove_dir_all(dir);
        return;
    }
    let rig = good();
    *rig.on_open.borrow_mut() = Some(Box::new(|n| {
        if n == 2 {
            for folder in private_folders() {
                let sub = folder.join("locked");
                std::fs::create_dir(&sub).unwrap();
                std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o000)).unwrap();
            }
        }
    }));
    let r = rig.go(&args(&out, &[]), None, None);
    let left = private_folders();
    for folder in &left {
        let _ = std::fs::set_permissions(
            folder.join("locked"),
            std::fs::Permissions::from_mode(0o700),
        );
    }
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(out.exists());
    assert_eq!(left.len(), 1);
    assert!(
        r.err.contains("could not be removed") && r.err.contains(&left[0].display().to_string()),
        "{}",
        r.err
    );
    for folder in left {
        let _ = std::fs::remove_dir_all(folder);
    }
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-17 (H6.18)
#[test]
fn a_planted_serial_number_and_key_are_in_no_output_of_the_command() {
    let _serial = serial();
    let dir = scratch("planted");
    let serial_number = "PLANTED-SERIAL-0042";
    let key = "c15a7e90b3d2f4a6e8091b2c3d4e5f60";
    let mut runs: Vec<Out> = Vec::new();
    // good runs: text, JSON, and with the kept stream
    for extra in [&[][..], &["--json"][..], &["--json", "--keep-packed"][..]] {
        let out = dir.join(format!("good-{}.out", extra.len()));
        let rig = rig(
            FakeRadio::with_stream(MODEL, stream("image_planted.stream")),
            0x0A11,
        );
        let r = rig.go(&args(&out, extra), Some(&dir), None);
        assert_eq!(r.code, 0, "{}", r.err);
        assert_eq!(std::fs::read(&out).unwrap(), stream("image_planted.image"));
        runs.push(r);
    }
    // failure runs: each step, a write that fails, and an image that fails its checks
    for (opcode, mode) in [
        (0x01C5, Fail::Status(1)),
        (0x01D3, Fail::Silent),
        (0x01C7, Fail::Cut),
        (0x01C6, Fail::Silent),
    ] {
        for json in [false, true] {
            let mut radio = FakeRadio::with_stream(MODEL, stream("image_planted.stream"));
            radio.fail_at = Some(opcode);
            radio.mode = mode;
            let extra: &[&str] = if json { &["--json"] } else { &[] };
            let r = rig(radio, 0x0A11).go(&args(&dir.join("fail.out"), extra), None, None);
            assert_ne!(r.code, 0);
            runs.push(r);
        }
    }
    let taken = dir.join("taken.out");
    std::fs::write(&taken, b"x").unwrap();
    runs.push(good_planted().go(&args(&taken, &[]), None, None));
    let rig = rig(
        FakeRadio::with_stream(MODEL, stream("image_table.stream")),
        0x0A11,
    );
    runs.push(rig.go(&args(&dir.join("table.out"), &["--json"]), None, None));
    for (i, r) in runs.iter().enumerate() {
        for text in [&r.out, &r.err] {
            let lower = text.to_lowercase();
            assert!(
                !text.contains(serial_number) && !lower.contains(key),
                "run {i}: {text}"
            );
            // only the run with `--keep-packed` (the third) shows the kit's file name, which holds a hash
            if i != 2 {
                assert!(!has_hex_run(text, 64), "run {i}: {text}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

fn good_planted() -> Rig {
    rig(
        FakeRadio::with_stream(MODEL, stream("image_planted.stream")),
        0x0A11,
    )
}

/// Whether `text` holds a run of at least `n` hexadecimal digits.
fn has_hex_run(text: &str, n: usize) -> bool {
    let mut run = 0;
    for c in text.chars() {
        run = if c.is_ascii_hexdigit() { run + 1 } else { 0 };
        if run >= n {
            return true;
        }
    }
    false
}

/// The lines of stderr without the progress line.
fn elines(err: &str) -> impl Iterator<Item = &str> {
    err.lines().filter(|l| !l.starts_with("reading the radio"))
}

const BANNED: [&str; 5] = [
    "first family",
    "older family",
    "first_family",
    "older_family",
    "older_variant",
];

// REQ-5, REQ-6
#[test]
fn the_help_of_radio_read_uses_the_user_words() {
    let _serial = serial();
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
    for want in [
        "Read the codeplug of the connected radio and save it to OUT or to a default file name (read-only; Ctrl-C waits for the radio and then stops the read)",
        "The new file for the codeplug; it must not exist. Without OUT: <MODEL>.img in the current folder",
        "Read a model that is not tested with hydra yet (this run only; a radio whose series is not known is refused)",
        "Keep the packed stream and its sidecar in the backup folder of hydra",
    ] {
        assert!(help.contains(want), "{want}: {help}");
    }
    let lower = help.to_lowercase();
    for banned in BANNED {
        assert!(!lower.contains(banned), "{banned}: {help}");
    }
    assert!(
        !lower.contains("family") && !lower.contains("frame"),
        "{help}"
    );
}

// REQ-3
#[test]
fn a_good_read_of_the_listed_model_shows_the_tested_status_and_the_packed_line() {
    let _serial = serial();
    let dir = scratch("listed");
    let out = dir.join("image.out");
    const LISTED: &str = "HP785-000G0000-MB00DC-Uv-0-G";
    let r = rig(
        FakeRadio::with_stream(LISTED, stream("image_listed.stream")),
        0x0A11,
    )
    .go(&args(&out, &["--keep-packed"]), Some(&dir), None);
    assert_eq!(r.code, 0, "{}", r.err);
    let lines: Vec<&str> = r.out.lines().collect();
    assert_eq!(lines[0], "radio: Hytera HP785");
    assert_eq!(lines[1], format!("model text: {LISTED}"));
    assert_eq!(lines[4], "status: tested with hydra");
    assert!(lines[5].starts_with("size: ") && lines[5].ends_with(" bytes)"));
    assert!(lines[6].starts_with("saved to: "));
    assert!(lines[7].starts_with("packed stream kept at: "));
    assert_eq!(
        lines[8],
        "note: these files can hold passwords, keys and the serial number: keep them private"
    );
    let size = std::fs::metadata(&out).unwrap().len();
    assert!(
        lines[5].contains(&format!("({size} bytes)")),
        "{}",
        lines[5]
    );
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-12
#[test]
fn a_radio_whose_series_is_not_known_gets_the_series_message() {
    let _serial = serial();
    let dir = scratch("series");
    let out = dir.join("image.out");
    for flag in [false, true] {
        let rig = rig_with("ZZ999-SYN-A");
        let base: Vec<&str> = if flag {
            args(&out, &[])
        } else {
            vec!["radio-read", out.to_str().unwrap()]
        };
        let r = rig.go(&base, None, None);
        assert_eq!(r.code, 4, "{}", r.err);
        let lines: Vec<&str> = elines(&r.err).collect();
        assert_eq!(
            lines[0],
            "error: hydra cannot read this radio: its series is not known. hydra reads only radios of the series HP7/HM7. Nothing was read."
        );
        assert_eq!(
            lines[1],
            "detail: the series of the model text ZZ999-SYN-A is not known"
        );
        assert_eq!(rig.count(0x01C5), 0);
        let json: Vec<&str> = [base.as_slice(), &["--json"]].concat();
        let j = rig.go(&json, None, None);
        let v: Value = serde_json::from_str(&j.out).unwrap();
        assert_eq!(v["code"], "family-not-first");
        assert_eq!(j.code, 4);
        for banned in BANNED {
            assert!(
                !r.err.contains(banned) && !j.out.replace("family-not-first", "").contains(banned)
            );
        }
        assert!(!out.exists());
    }
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-8, REQ-10, REQ-11, REQ-7
#[test]
fn the_errors_of_a_user_have_messages_for_radio_read() {
    let _serial = serial();
    let dir = scratch("messages");
    let out = dir.join("image.out");
    // no device
    let none = Rig {
        fake: FakeUsb::new(),
        opens: Rc::new(Cell::new(0)),
        on_open: Rc::new(RefCell::new(None)),
    };
    let r = none.go(&args(&out, &[]), None, None);
    assert_eq!(
        elines(&r.err).next().unwrap(),
        "error: No supported Hytera radio found. Switch the radio on and connect it by USB."
    );
    assert!(
        elines(&r.err).nth(1).unwrap().starts_with("detail: "),
        "{}",
        r.err
    );
    assert!(r.out.is_empty());
    assert!(none.fake.outs().is_empty());
    let j = none.go(&args(&out, &["--json"]), None, None);
    let v: Value = serde_json::from_str(&j.out).unwrap();
    assert_eq!(v["code"], "io");
    assert!(v["detail"].as_str().unwrap().contains("238b"), "{v}");
    assert_eq!(j.code, r.code);
    // held interface, denied access
    for (held, message) in [
        (true, "The radio is in use by another program. Close the other program and try again."),
        (false, "hydra has no permission to use the USB device of the radio. Give your user access to the device (on Linux with a device permission rule) and try again. Run `hydra udev-rule` for the rule that gives your user access."),
    ] {
        let rig = good();
        if held {
            rig.fake.hold_interface(2);
        } else {
            rig.fake.deny_open(true);
        }
        let r = rig.go(&args(&out, &[]), None, None);
        assert_eq!(elines(&r.err).next().unwrap(), format!("error: {message}"), "{}", r.err);
        assert!(elines(&r.err).nth(1).unwrap().starts_with("detail: "));
        assert!(rig.fake.outs().is_empty());
        let j = rig.go(&args(&out, &["--json"]), None, None);
        let v: Value = serde_json::from_str(&j.out).unwrap();
        assert_eq!(v["message"], message);
        assert!(v["detail"].is_string());
        assert_eq!(v["code"], "io");
    }
    // no answer at identify (nothing answers), at connect and at a block
    for (opcode, silent) in [(None, true), (Some(0x01C5), true), (Some(0x01D3), true)] {
        let mut radio = FakeRadio::with_stream(MODEL, stream("image_a.stream"));
        if let Some(opcode) = opcode {
            radio.fail_at = Some(opcode);
            radio.mode = Fail::Silent;
        } else if silent {
            radio.fail_at = Some(0x0205);
            radio.mode = Fail::Silent;
        }
        let r = rig(radio, 0x0A11).go(&args(&out, &[]), None, None);
        assert_ne!(r.code, 0);
        assert_eq!(
            elines(&r.err).next().unwrap(),
            "error: The radio did not answer. Check that the radio is switched on and that the USB cable is connected, then try again.",
            "{opcode:?}: {}",
            r.err
        );
        assert!(r.err.contains("detail: "), "{}", r.err);
        assert!(!out.exists());
    }
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-3, REQ-4
#[test]
fn several_radios_give_the_message_and_open_and_write_nothing() {
    let _serial = serial();
    let message = "Several supported Hytera radios are connected. Connect only one radio and try again. Nothing was read.";
    let dir = scratch("several");
    let out = dir.join("image.out");
    for json in [false, true] {
        let rig = good();
        rig.fake.plug(VENDOR, 0x0A11, 512);
        let mut args = vec![
            "radio-read",
            out.to_str().unwrap(),
            "--allow-untested-model",
        ];
        if json {
            args.push("--json");
        }
        let r = rig.go(&args, None, None);
        assert!(rig.fake.outs().is_empty());
        assert!(!out.exists());
        if json {
            let v: Value = serde_json::from_str(&r.out).unwrap();
            assert_eq!(v["message"], message);
            assert!(v["detail"].as_str().unwrap().contains("device-ambiguous:"));
            assert_eq!(
                r.code,
                rigpack_io::report::exit_of_code(v["code"].as_str().unwrap())
            );
        } else {
            assert!(r.out.is_empty(), "{}", r.out);
            let lines: Vec<&str> = r
                .err
                .lines()
                .skip_while(|l| !l.starts_with("error: "))
                .collect();
            assert_eq!(lines[0], format!("error: {message}"));
            assert!(
                lines[1].starts_with("detail: io: device-ambiguous:"),
                "{}",
                r.err
            );
            assert_ne!(r.code, 0);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Run `f` with the current folder set to `dir`; the folder is restored after it, also after a panic. The callers hold
/// the serial lock.
fn in_dir<T>(dir: &Path, f: impl FnOnce() -> T) -> T {
    struct Restore(PathBuf);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.0);
        }
    }
    let _restore = Restore(std::env::current_dir().unwrap());
    std::env::set_current_dir(dir).unwrap();
    f()
}

const NO_OUT: [&str; 2] = ["radio-read", "--allow-untested-model"];

// REQ-1, REQ-3, REQ-7, REQ-9 (H6.15, H6.17, H13.19): no OUT saves to `<MODEL>.img` in the current folder.
#[test]
fn a_read_with_no_out_saves_to_the_default_name_in_the_current_folder() {
    let _serial = serial();
    let dir = scratch("default");
    let rig = good();
    let r = in_dir(&dir, || rig.go(&NO_OUT, None, None));
    assert_eq!(r.code, 0, "{}", r.err);
    let file = dir.join("HP785.img");
    assert_eq!(std::fs::read(&file).unwrap(), stream("image_a.image"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    let lines: Vec<&str> = r.out.lines().collect();
    assert_eq!(lines[6], "saved to: HP785.img");
    assert_eq!(lines.len(), 8, "{}", r.out);
    // the device is opened as often as with an OUT
    let with_out = good();
    let out = dir.join("other.out");
    assert_eq!(with_out.go(&args(&out, &[]), None, None).code, 0);
    assert_eq!(rig.opens.get(), with_out.opens.get());
    assert_eq!(rig.opens.get(), 2);
    // JSON
    let rig = good();
    let j = in_dir(&dir, || {
        let _ = std::fs::remove_file("HP785.img");
        let mut a = NO_OUT.to_vec();
        a.push("--json");
        rig.go(&a, None, None)
    });
    assert_eq!(j.code, 0, "{}", j.err);
    let v: Value = serde_json::from_str(&j.out).unwrap();
    assert_eq!(v["image_file"], "HP785.img");
    assert!(dir.join("HP785.img").exists());
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-4 (H6.15): a name that is taken is skipped and its entry is not touched.
#[test]
fn a_default_name_that_is_taken_is_skipped() {
    let _serial = serial();
    let dir = scratch("taken");
    std::fs::write(dir.join("HP785.img"), b"keep me").unwrap();
    let r = in_dir(&dir, || good().go(&NO_OUT, None, None));
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(std::fs::read(dir.join("HP785.img")).unwrap(), b"keep me");
    assert_eq!(
        std::fs::read(dir.join("HP785_2.img")).unwrap(),
        stream("image_a.image")
    );
    assert!(r.out.contains("saved to: HP785_2.img"), "{}", r.out);
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-4 (H6.15): a dangling symbolic link is an entry; it is not followed.
#[cfg(unix)]
#[test]
fn a_dangling_link_at_the_default_name_is_not_followed() {
    let _serial = serial();
    let dir = scratch("dangling");
    let target = dir.join("nowhere");
    std::os::unix::fs::symlink(&target, dir.join("HP785.img")).unwrap();
    let r = in_dir(&dir, || good().go(&NO_OUT, None, None));
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(std::fs::read_link(dir.join("HP785.img")).unwrap(), target);
    assert!(!target.exists());
    assert!(dir.join("HP785_2.img").exists());
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-4 (H6.15): a file that appears at the chosen name after the choice and before the write is kept.
#[test]
fn a_file_that_appears_at_the_chosen_name_is_kept_and_the_next_name_is_used() {
    let _serial = serial();
    let dir = scratch("race");
    let rig = good();
    let path = dir.join("HP785.img");
    *rig.on_open.borrow_mut() = Some(Box::new(move |n| {
        if n == 2 {
            std::fs::write(&path, b"another process").unwrap();
        }
    }));
    let r = in_dir(&dir, || rig.go(&NO_OUT, None, None));
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(
        std::fs::read(dir.join("HP785.img")).unwrap(),
        b"another process"
    );
    assert_eq!(
        std::fs::read(dir.join("HP785_2.img")).unwrap(),
        stream("image_a.image")
    );
    let _ = std::fs::remove_dir_all(dir);
}

fn fill_names(dir: &Path) {
    std::fs::write(dir.join("HP785.img"), b"x").unwrap();
    for n in 2..=99 {
        std::fs::write(dir.join(format!("HP785_{n}.img")), b"x").unwrap();
    }
}

const ALL_TAKEN: &str = "The file names HP785.img to HP785_99.img exist already. hydra never overwrites a file. Give the name of a new file.";

// REQ-5 (H6.15, H13.24): all 99 names taken: refused before the read starts.
#[test]
fn all_default_names_taken_refuses_before_the_read() {
    let _serial = serial();
    let dir = scratch("all-taken");
    fill_names(&dir);
    let rig = good();
    let r = in_dir(&dir, || rig.go(&NO_OUT, None, None));
    assert_eq!(r.code, 1, "{}", r.err);
    assert!(r.out.is_empty());
    assert_eq!(
        elines(&r.err).next().unwrap(),
        format!("error: {ALL_TAKEN}")
    );
    assert_eq!(rig.opens.get(), 1, "only the identify device is opened");
    assert_eq!(rig.count(0x01C5), 0);
    assert_eq!(rig.count(0x01C6), 0);
    assert_eq!(rig.count(0x01C7), 0);
    let mut a = NO_OUT.to_vec();
    a.push("--json");
    let j = in_dir(&dir, || good().go(&a, None, None));
    let v: Value = serde_json::from_str(&j.out).unwrap();
    assert_eq!(v["code"], "out-exists");
    assert_eq!(v["message"], ALL_TAKEN);
    assert_eq!(j.code, 1);
    assert_eq!(entries(&dir).len(), 99);
    for f in entries(&dir) {
        assert_eq!(std::fs::read(dir.join(f)).unwrap(), b"x");
    }
    // the refusal of the series comes first
    let rig = rig_with("ZZ999-SYN-A");
    let r = in_dir(&dir, || rig.go(&NO_OUT, None, None));
    assert_eq!(r.code, 4, "{}", r.err);
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-5 (H6.15, decision c): all names taken after the read: no image, and the packed stream is named with the flag.
#[test]
fn all_names_taken_after_the_read_fails_and_names_the_kept_stream_only_with_the_flag() {
    let _serial = serial();
    let dir = scratch("all-race");
    for keep in [false, true] {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let rig = good();
        let folder = dir.clone();
        *rig.on_open.borrow_mut() = Some(Box::new(move |n| {
            if n == 2 {
                fill_names(&folder);
            }
        }));
        let mut a = NO_OUT.to_vec();
        if keep {
            a.push("--keep-packed");
        }
        let r = in_dir(&dir, || rig.go(&a, Some(&dir), None));
        assert_eq!(r.code, 1, "{}", r.err);
        assert!(r.err.contains(ALL_TAKEN), "{}", r.err);
        assert_eq!(
            r.err.contains("The packed stream stays at"),
            keep,
            "{}",
            r.err
        );
        assert!(r.out.is_empty());
        for f in entries(&dir).iter().filter(|f| f.ends_with(".img")) {
            assert_eq!(std::fs::read(dir.join(f)).unwrap(), b"x");
        }
        assert!(private_folders().is_empty());
    }
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-6 (H6.15): a current folder that cannot take a new file opens no device.
#[cfg(unix)]
#[test]
fn a_current_folder_that_cannot_take_a_new_file_opens_no_device() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = serial();
    let dir = scratch("cwd-ro");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    if std::fs::File::create(dir.join("probe")).is_ok() {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(dir);
        return;
    }
    let rig = good();
    let r = in_dir(&dir, || rig.go(&NO_OUT, None, None));
    assert_eq!(r.code, 1, "{}", r.err);
    assert!(r.err.contains("cannot take a new file"), "{}", r.err);
    assert_eq!(rig.opens.get(), 0);
    assert!(entries(&dir).is_empty());
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-7 (H6.18): with no OUT, a planted serial number and key are in no output.
#[test]
fn a_planted_serial_number_and_key_are_in_no_output_with_no_out() {
    let _serial = serial();
    let dir = scratch("planted-no-out");
    let r = in_dir(&dir, || good_planted().go(&NO_OUT, None, None));
    assert_eq!(r.code, 0, "{}", r.err);
    for text in [&r.out, &r.err] {
        assert!(!text.contains("PLANTED-SERIAL-0042"));
        assert!(!text
            .to_lowercase()
            .contains("c15a7e90b3d2f4a6e8091b2c3d4e5f60"));
        assert!(!has_hex_run(text, 64));
    }
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-1 (H13.19): no OUT is not a usage error; an extra argument and an unknown option are.
#[test]
fn radio_read_with_no_out_is_not_a_usage_error() {
    let _serial = serial();
    let rig = good();
    for args in [vec!["radio-read", "a", "b"], vec!["radio-read", "--other"]] {
        assert_eq!(rig.go(&args, None, None).code, 2, "{args:?}");
        assert_eq!(rig.opens.get(), 0);
    }
}
