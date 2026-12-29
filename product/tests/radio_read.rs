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

// REQ-3
#[test]
fn the_verified_model_is_read_without_the_flag_and_a_changed_text_is_not() {
    let _serial = serial();
    let dir = scratch("verified");
    let out = dir.join("image.out");
    const LISTED: &str = "HP785-000G0000-MB00DC-Uv-0-G";
    let rig = rig(
        FakeRadio::with_stream(LISTED, stream("image_listed.stream")),
        0x0A11,
    );
    let r = rig.go(&["radio-read", out.to_str().unwrap()], None, None);
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(std::fs::read(&out).unwrap(), {
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../conformance/stream/image_listed.image"),
        )
        .unwrap()
    });
    let _ = std::fs::remove_file(&out);
    let other = LISTED.replace("-G", "-H");
    let rig = rig_with(&other);
    let r = rig.go(&["radio-read", out.to_str().unwrap()], None, None);
    assert_eq!(r.code, 4);
    assert!(r.err.contains("--allow-untested-model") && r.err.contains(&other));
    assert!(!out.exists());
    let _ = std::fs::remove_dir_all(dir);
}

fn rig_with(model: &str) -> Rig {
    rig(
        FakeRadio::with_stream(model, stream("image_listed.stream")),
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
