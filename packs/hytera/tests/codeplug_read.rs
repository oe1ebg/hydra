//! Tests of the codeplug read (capability codeplug-read). Every device and every radio is synthetic: the kit's fake USB
//! and the fake radio of `support`. The packed streams are the tracked synthetic files of `conformance/stream`. No test
//! opens a real device.

mod support;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use hydra_pack::read::{
    check_stream, read_codeplug, read_codeplug_checked, CodeplugRead, ImageError, ReadError,
    ReadOptions, CABLE_HINT, OFF_ON_HINT, PASSWORD_HINT,
};
use hydra_pack::unpack::{unpack, UnpackError};
use rigpack_io::usb::fake::{FakeUsb, InStep};
use rigpack_io::{Clock, DriverError, Interrupt, PacketOpener};
use support::{opcode_of, Fail, FakeRadio};

const VENDOR: u16 = 0x238B;
const FIRST: u16 = 0x0A11;
const SECOND: u16 = 0x0A12;
const MODEL_A: &str = "HP785-SYN-A";
const MODEL_LISTED: &str = "HP785-000G0000-MB00DC-Uv-0-G";
const MODEL_LISTED_2: &str = "HM785-000G000D-0B00DC-Uv-H-K";

struct NoWait;

impl Clock for NoWait {
    fn sleep(&mut self, _ms: u64) {}
}

fn file(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/stream")
        .join(name);
    std::fs::read(path).expect("the tracked stream file exists")
}

fn scratch(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("hydra-read-{}-{tag}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// ---- the unpacker ----------------------------------------------------------------------------------------------------

// REQ-11
#[test]
fn every_synthetic_stream_unpacks_to_its_image() {
    for name in [
        "image_a",
        "image_a_marker",
        "image_a_stdlib",
        "image_listed",
        "image_listed_2",
        "cover_ops",
        "cover_marker",
        "cover_far",
        "cover_small_dict",
    ] {
        let image_name = if name == "image_a_stdlib" {
            "image_a.image".to_string()
        } else {
            format!("{name}.image")
        };
        let unpacked =
            unpack(&file(&format!("{name}.stream"))).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(unpacked.image, file(&image_name), "{name}");
    }
}

// REQ-11
#[test]
fn a_cut_or_extended_stream_gives_a_stated_error() {
    for name in ["cover_ops", "cover_marker", "image_a"] {
        let stream = file(&format!("{name}.stream"));
        for cut in 0..stream.len() {
            let e = unpack(&stream[..cut]).expect_err(&format!("{name} cut at {cut}"));
            assert!(!e.to_string().is_empty());
        }
        let mut more = stream.clone();
        more.push(0);
        assert!(unpack(&more).is_err(), "{name} with a byte more");
        more.pop();
        more.extend([1, 2, 3, 4]);
        assert!(unpack(&more).is_err(), "{name} with bytes more");
    }
}

// REQ-11
#[test]
fn the_header_checks_name_their_reason() {
    let good = file("cover_ops.stream");
    let mut s = good.clone();
    s[0] = 0x5C;
    assert_eq!(unpack(&s), Err(UnpackError::Properties(0x5C)));
    let mut s = good.clone();
    s[1..5].copy_from_slice(&((1u32 << 20) + 1).to_le_bytes());
    assert_eq!(unpack(&s), Err(UnpackError::Dictionary((1 << 20) + 1)));
    let mut s = good.clone();
    s[1..5].copy_from_slice(&(1u32 << 20).to_le_bytes());
    assert!(unpack(&s).is_ok(), "a dictionary of 1 MiB is the limit");
    let size = u32::from_le_bytes(good[5..9].try_into().unwrap());
    for wrong in [size - 1, size + 1] {
        let mut s = good.clone();
        s[5..9].copy_from_slice(&wrong.to_le_bytes());
        assert!(unpack(&s).is_err(), "size {wrong}");
    }
    // A size field over 64 MiB is refused before the decoding, and no memory goes to it.
    let mut s = good.clone();
    s[5..9].copy_from_slice(&((64u32 << 20) + 1).to_le_bytes());
    assert_eq!(unpack(&s), Err(UnpackError::OutputLimit((64 << 20) + 1)));
    let mut s = good;
    s[13] = 1;
    assert_eq!(unpack(&s), Err(UnpackError::Damaged));
}

// REQ-11, REQ-18
#[test]
fn a_changed_byte_gives_the_result_of_the_standard_library() {
    let doc: serde_json::Value = serde_json::from_slice(&file("flips.json")).unwrap();
    let stream = file(doc["stream"].as_str().unwrap());
    let flips = doc["flips"].as_array().unwrap();
    assert!(flips.len() > 20);
    let mut errors = 0;
    for f in flips {
        let mut s = stream.clone();
        s[f["offset"].as_u64().unwrap() as usize] ^= f["xor"].as_u64().unwrap() as u8;
        let expected = f["result"].as_str().unwrap();
        match unpack(&s) {
            Ok(u) => {
                let hex: String = u.image.iter().map(|b| format!("{b:02x}")).collect();
                assert_eq!(hex, expected, "{f}");
            }
            Err(_) => {
                errors += 1;
                assert_eq!(expected, "error", "{f}");
            }
        }
    }
    assert!(errors > 0);
}

// REQ-11, REQ-18
#[test]
fn an_image_of_4_5_mb_unpacks() {
    let dir = scratch("big");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/stream/generate.py");
    let status = std::process::Command::new("python3")
        .arg("-B")
        .arg(script)
        .arg("--big")
        .arg(&dir)
        .status()
        .expect("python3 runs");
    assert!(status.success());
    let stream = std::fs::read(dir.join("big.stream")).unwrap();
    let image = std::fs::read(dir.join("big.image")).unwrap();
    assert!(image.len() > 4_000_000);
    assert!(unpack(&stream).unwrap().image == image);
    let _ = std::fs::remove_dir_all(dir);
}

// ---- the checks after the read ---------------------------------------------------------------------------------------

// REQ-12
#[test]
fn the_checks_of_the_image() {
    let (image, layout, warnings) = check_stream(&file("image_a.stream")).unwrap();
    assert_eq!(image, file("image_a.image"));
    assert!(!layout.is_empty());
    assert!(warnings.is_empty());
    // a length field that differs from the stream length is a warning
    let mut s = file("image_a.stream");
    s[9] ^= 1;
    let (_, _, warnings) = check_stream(&s).unwrap();
    assert_eq!(warnings.len(), 1);
    // an image that fails the header check, and one whose length differs from the module table length
    assert!(matches!(
        check_stream(&file("cover_ops.stream")),
        Err(ImageError::Directory(_))
    ));
    assert!(matches!(
        check_stream(&file("image_table.stream")),
        Err(ImageError::ModuleTable { .. })
    ));
    assert!(matches!(
        check_stream(&[1, 2, 3]),
        Err(ImageError::Unpack(_))
    ));
}

// ---- the read against the fake radio ---------------------------------------------------------------------------------

struct Rig {
    fake: FakeUsb,
}

fn rig(radio: FakeRadio, product: u16) -> Rig {
    let fake = FakeUsb::new();
    fake.plug(VENDOR, product, 512);
    let radio = Rc::new(RefCell::new(radio));
    let shared = radio.clone();
    fake.respond_with_steps(move |out| {
        let mut radio = shared.borrow_mut();
        let transfers = radio.respond(out);
        if radio.disconnected {
            return vec![InStep::Disconnect];
        }
        transfers.into_iter().map(InStep::Packet).collect()
    });
    Rig { fake }
}

impl Rig {
    fn opcodes(&self) -> Vec<u16> {
        self.fake
            .outs()
            .into_iter()
            .map(|(_, b)| opcode_of(&b))
            .collect()
    }

    fn count(&self, opcode: u16) -> usize {
        self.opcodes().into_iter().filter(|o| *o == opcode).count()
    }

    fn run(
        &self,
        allow: bool,
        dir: &Path,
        interrupt: Option<&mut dyn Interrupt>,
    ) -> Result<CodeplugRead, ReadError> {
        let fake = self.fake.clone();
        let mut open = move |settings: &rigpack_proto::UsbSettings| {
            Box::new(fake.opener(settings.clone(), Box::new(NoWait))) as Box<dyn PacketOpener>
        };
        read_codeplug(
            &mut open,
            &mut NoWait,
            interrupt,
            &ReadOptions {
                allow_untested_model: allow,
                backup_dir: dir,
            },
        )
    }
}

fn good_rig() -> Rig {
    rig(
        FakeRadio::with_stream(MODEL_A, file("image_a.stream")),
        FIRST,
    )
}

// REQ-5, REQ-2, REQ-15
#[test]
fn a_good_read_sends_the_frames_in_order_and_gives_the_image() {
    let rig = good_rig();
    let dir = scratch("good");
    let done = rig.run(true, &dir, None).unwrap();
    assert_eq!(done.image, file("image_a.image"));
    assert_eq!(done.identity.model, MODEL_A);
    assert_eq!(
        std::fs::read(&done.stream_path).unwrap(),
        file("image_a.stream")
    );
    assert!(done.sidecar_path.exists());
    let blocks = file("image_a.stream").len().div_ceil(1500);
    let mut want = vec![0xFE, 0x0205, 0x0203, 0x0201, 0x0201, 0x0201]; // first open
    want.extend([0xFE, 0x01C5, 0x01D3]); // second open
    want.extend(vec![0x01C7; blocks]);
    want.push(0x01C6);
    assert_eq!(rig.opcodes(), want);
    assert_eq!(rig.fake.opened().len(), 2);
    assert_eq!(rig.count(0x01C6), 1);
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-2, REQ-1
#[test]
fn the_status_and_the_family_decide_before_the_read() {
    let dir = scratch("refuse");
    // not listed, no flag: refused after the identify, naming the model, the status and the flag
    let unlisted = good_rig();
    let e = unlisted.run(false, &dir, None).unwrap_err();
    assert!(matches!(e, ReadError::Untested { .. }));
    let text = e.to_string();
    assert!(
        text.contains(MODEL_A)
            && text.contains("unknown")
            && text.contains("--allow-untested-model")
    );
    assert_eq!(unlisted.opcodes().len(), 6);
    assert_eq!(unlisted.fake.opened().len(), 1);
    // the verified model of the list: read without the flag, and the identity says verified
    let done = rig_for_listed().run(false, &dir, None).unwrap();
    assert_eq!(done.image, file("image_listed.image"));
    assert_eq!(done.identity.model, MODEL_LISTED);
    assert_eq!(done.identity.model_status.name(), "verified");
    // the second verified model, with its own stream
    let done = rig(
        FakeRadio::with_stream(MODEL_LISTED_2, file("image_listed_2.stream")),
        FIRST,
    )
    .run(false, &dir, None)
    .unwrap();
    assert_eq!(done.image, file("image_listed_2.image"));
    assert_eq!(done.identity.model, MODEL_LISTED_2);
    assert_eq!(done.identity.model_status.name(), "verified");
    // a first-family text that differs in one character from a listed text is unknown: refused without the flag (one
    // open, no enter frame), and read with it
    for (listed, stream_name) in [
        (MODEL_LISTED, "image_listed.stream"),
        (MODEL_LISTED_2, "image_listed_2.stream"),
    ] {
        let other = format!("{}X", &listed[..listed.len() - 1]);
        let changed = || rig(FakeRadio::with_stream(&other, file(stream_name)), FIRST);
        let refused = changed();
        let e = refused.run(false, &dir, None).unwrap_err();
        assert!(matches!(e, ReadError::Untested { .. }), "{e}");
        let text = e.to_string();
        assert!(
            text.contains(&other)
                && text.contains("unknown")
                && text.contains("--allow-untested-model")
        );
        assert_eq!(refused.count(0x01C5), 0);
        assert_eq!(refused.fake.opened().len(), 1);
        // with the flag the status gate lets it pass: the read goes on and stops at the model text of the stream
        let e = changed().run(true, &dir, None).unwrap_err();
        assert!(matches!(e, ReadError::Read(_)), "{e}");
    }
    // a family that is not known: refused also with the flag, no enter frame and no second open
    for model in ["XYZ-100", "HP78-1", ""] {
        let rig = rig_model_only(model);
        let e = rig.run(true, &dir, None).unwrap_err();
        assert!(
            matches!(e, ReadError::FamilyNotFirst { .. }) || matches!(e, ReadError::Identify(_)),
            "{e}"
        );
        assert_eq!(rig.count(0x01C5), 0);
        assert_eq!(rig.fake.opened().len(), 1);
    }
    let _ = std::fs::remove_dir_all(dir);
}

// H6.1 (caller hook): the hook sees the identity after the checks and before the read device is opened, and a refusal
// sends no read frame.
#[test]
fn the_hook_of_the_checked_entry_gets_the_identity_and_can_only_refuse() {
    let dir = scratch("hook");
    let run =
        |rig: &Rig,
         allow: bool,
         hook: &mut dyn FnMut(&hydra_pack::identity::RadioIdentity) -> Result<(), String>| {
            let fake = rig.fake.clone();
            let mut open = move |settings: &rigpack_proto::UsbSettings| {
                Box::new(fake.opener(settings.clone(), Box::new(NoWait))) as Box<dyn PacketOpener>
            };
            read_codeplug_checked(
                &mut open,
                &mut NoWait,
                None,
                &ReadOptions {
                    allow_untested_model: allow,
                    backup_dir: &dir,
                },
                hook,
            )
        };
    // a good read: the hook runs once, with the identity
    let rig = good_rig();
    let mut seen = Vec::new();
    let done = run(&rig, true, &mut |i| {
        seen.push(i.model.clone());
        Ok(())
    })
    .unwrap();
    assert_eq!(seen, [MODEL_A]);
    assert_eq!(done.image, file("image_a.image"));
    assert_eq!(rig.fake.opened().len(), 2);
    // a refusal: no read frame and no second open
    let rig = good_rig();
    let e = run(&rig, true, &mut |_| Err("no".to_string())).unwrap_err();
    assert!(matches!(e, ReadError::Refused(ref r) if r == "no"), "{e}");
    assert_eq!(rig.count(0x01C5), 0);
    assert_eq!(rig.fake.opened().len(), 1);
    // the checks run before the hook
    let rig = good_rig();
    let mut called = false;
    let e = run(&rig, false, &mut |_| {
        called = true;
        Ok(())
    })
    .unwrap_err();
    assert!(matches!(e, ReadError::Untested { .. }));
    assert!(!called);
    let _ = std::fs::remove_dir_all(dir);
}

fn rig_for_listed() -> Rig {
    rig(
        FakeRadio::with_stream(MODEL_LISTED, file("image_listed.stream")),
        FIRST,
    )
}

fn rig_model_only(model: &str) -> Rig {
    rig(FakeRadio::with_model(model), FIRST)
}

// REQ-3
#[test]
fn a_device_of_another_product_id_is_not_opened_for_the_read() {
    let dir = scratch("pid");
    let rig = rig(
        FakeRadio::with_stream(MODEL_A, file("image_a.stream")),
        SECOND,
    );
    let e = rig.run(true, &dir, None).unwrap_err();
    assert!(matches!(e, ReadError::Read(_)), "{e}");
    // only the six frames of the identify run, and one open
    assert_eq!(rig.opcodes().len(), 6);
    assert_eq!(rig.fake.opened().len(), 1);
    assert_eq!(rig.count(0x01C5), 0);
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-7
#[test]
fn the_block_addresses_start_at_0_and_have_no_gap() {
    let full = file("cover_far.stream");
    for length in [3000usize, 6240, 1500, 1501] {
        let stream = full[..length].to_vec();
        let mut radio = FakeRadio::with_stream(MODEL_A, stream);
        radio.image_size = u32::from_le_bytes(full[5..9].try_into().unwrap());
        let rig = rig(radio, FIRST);
        let dir = scratch("blocks");
        let result = rig.run(true, &dir, None);
        assert!(result.is_err(), "{length}: the stream is no image");
        let mut next = 0usize;
        for (_, bytes) in rig.fake.outs().into_iter().skip(6) {
            if opcode_of(&bytes) == 0x01C7 {
                let address = u32::from_le_bytes(bytes[23..27].try_into().unwrap()) as usize;
                let count = u16::from_le_bytes(bytes[27..29].try_into().unwrap()) as usize;
                assert_eq!(address, next, "{length}");
                next = address + count;
            }
        }
        assert_eq!(next, length);
        let _ = std::fs::remove_dir_all(dir);
    }
}

// REQ-7
#[test]
fn the_gate_admits_blocks_only_up_to_the_announced_length() {
    use hydra_pack::proto::{block_request, gate_check};
    assert!(gate_check(FIRST, &block_request(1500, 1500), Some(3000)).is_ok());
    assert!(gate_check(FIRST, &block_request(1500, 1501), Some(3000)).is_err());
    assert!(gate_check(FIRST, &block_request(0, 1500), None).is_err());
}

// REQ-8, REQ-6, REQ-9
#[test]
fn a_failure_at_each_step_sends_one_leave_frame_after_the_enter_frame() {
    let cases: [(u16, Fail, &str); 9] = [
        (0x01C5, Fail::Silent, "enter"),
        (0x01C5, Fail::WrongOpcode, "enter"),
        (0x01C5, Fail::OuterChecksum, "enter"),
        (0x01C5, Fail::Status(1), "enter"),
        (0x01C5, Fail::Status(2), "enter"),
        (0x01D3, Fail::Silent, "prepare"),
        (0x01D3, Fail::Status(1), "prepare"),
        (0x01C7, Fail::Status(1), "block"),
        (0x01C6, Fail::Silent, "leave"),
    ];
    for (opcode, mode, step) in cases {
        let mut radio = FakeRadio::with_stream(MODEL_A, file("image_a.stream"));
        radio.fail_at = Some(opcode);
        radio.mode = mode;
        let rig = rig(radio, FIRST);
        let dir = scratch("fail");
        let e = rig.run(true, &dir, None).unwrap_err();
        let text = e.to_string();
        assert!(text.contains(step), "{opcode:#x} {mode:?}: {text}");
        if step != "leave" {
            assert_eq!(rig.count(0x01C6), 1, "{opcode:#x} {mode:?}");
        }
        if step == "enter" {
            assert_eq!(rig.count(0x01D3), 0, "{opcode:#x} {mode:?}");
            assert!(e.hints().contains(&PASSWORD_HINT), "{opcode:#x} {mode:?}");
        }
        if step == "leave" {
            assert!(e.hints().contains(&OFF_ON_HINT), "{e}");
            assert!(rig.count(0x01C6) >= 1);
        }
        assert!(
            std::fs::read_dir(&dir).unwrap().next().is_none(),
            "no stream is saved on failure"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}

// REQ-6
#[test]
fn a_lost_connect_answer_at_the_second_open_ends_at_the_connect_step() {
    let radio = Rc::new(RefCell::new(FakeRadio::with_stream(
        MODEL_A,
        file("image_a.stream"),
    )));
    let fake = FakeUsb::new();
    fake.plug(VENDOR, FIRST, 512);
    let shared = radio.clone();
    let connects = Rc::new(Cell::new(0));
    let seen = connects.clone();
    fake.respond_with_steps(move |out| {
        if out.len() == 12 {
            seen.set(seen.get() + 1);
            if seen.get() >= 2 {
                return vec![];
            }
        }
        shared
            .borrow_mut()
            .respond(out)
            .into_iter()
            .map(InStep::Packet)
            .collect()
    });
    let rig = Rig { fake };
    let dir = scratch("connect");
    let e = rig.run(true, &dir, None).unwrap_err();
    assert!(e.to_string().contains("connect"), "{e}");
    assert!(e.hints().contains(&CABLE_HINT));
    assert_eq!(rig.count(0x01C5), 0);
    assert_eq!(rig.count(0x01C6), 0);
    let _ = std::fs::remove_dir_all(dir);
}

/// A rig whose first session leaves old connect answers behind: they are queued after the last frame of the first
/// open. With `lose_second`, the radio gives no answer to the connect frame of the second open.
///
/// With `empty_first`, an empty packet comes before the old bytes.
fn rig_with_stale_bytes(lose_second: bool, empty_first: bool) -> Rig {
    let radio = Rc::new(RefCell::new(FakeRadio::with_stream(
        MODEL_A,
        file("image_a.stream"),
    )));
    let fake = FakeUsb::new();
    fake.plug(VENDOR, FIRST, 512);
    let shared = radio.clone();
    let connects = Rc::new(Cell::new(0));
    let identifies = Rc::new(Cell::new(0));
    let first_connect: Rc<RefCell<Vec<Vec<u8>>>> = Rc::new(RefCell::new(Vec::new()));
    fake.respond_with_steps(move |out| {
        let is_connect = out.len() == 12;
        if is_connect {
            connects.set(connects.get() + 1);
            if connects.get() >= 2 && lose_second {
                return vec![];
            }
        }
        let answers = shared.borrow_mut().respond(out);
        if is_connect && connects.get() == 1 {
            *first_connect.borrow_mut() = answers.clone();
        }
        let mut steps: Vec<InStep> = answers.into_iter().map(InStep::Packet).collect();
        if !is_connect && opcode_of(out) == 0x0201 {
            identifies.set(identifies.get() + 1);
            if identifies.get() == 3 {
                // The old bytes arrive behind the last answer of the first open.
                if empty_first {
                    steps.push(InStep::Packet(Vec::new()));
                }
                steps.extend(first_connect.borrow().iter().cloned().map(InStep::Packet));
            }
        }
        steps
    });
    Rig { fake }
}

// REQ-6
#[test]
fn old_bytes_at_open_are_dropped_and_the_read_is_good() {
    let rig = rig_with_stale_bytes(false, false);
    let dir = scratch("stale-good");
    let done = rig.run(true, &dir, None).unwrap();
    assert_eq!(done.image, file("image_a.image"));
    assert_eq!(rig.count(0x01C6), 1);
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-6
#[test]
fn old_bytes_do_not_answer_a_lost_connect_and_the_run_ends_at_connect() {
    let rig = rig_with_stale_bytes(true, false);
    let dir = scratch("stale-lost");
    let e = rig.run(true, &dir, None).unwrap_err();
    assert!(e.to_string().contains("connect"), "{e}");
    assert_eq!(rig.count(0x01C5), 0);
    assert_eq!(rig.count(0x01C6), 0);
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-12 (owner decision A)
#[test]
fn an_image_size_that_differs_from_the_prepare_answer_ends_the_read_at_the_first_block() {
    let mut radio = FakeRadio::with_stream(MODEL_A, file("image_a.stream"));
    radio.image_size += 1;
    let rig = rig(radio, FIRST);
    let dir = scratch("size");
    assert!(rig.run(true, &dir, None).is_err());
    assert_eq!(rig.count(0x01C7), 1);
    assert_eq!(rig.count(0x01C6), 1);
    assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-13
#[test]
fn a_model_that_differs_or_a_stream_that_does_not_unpack_gives_no_file() {
    let dir = scratch("identity");
    let rig = rig(
        FakeRadio::with_stream("HP785-OTHER", file("image_a.stream")),
        FIRST,
    );
    let e = rig.run(true, &dir, None).unwrap_err();
    assert_eq!(
        e.driver_error().map(DriverError::code),
        Some("model-mismatch")
    );
    let rig = rig_stream(file("cover_ops.stream"));
    let e = rig.run(true, &dir, None).unwrap_err();
    assert_eq!(
        e.driver_error().map(DriverError::code),
        Some("backup-unknown")
    );
    assert!(e.hints().iter().any(|h| h.contains("did not unpack")));
    let _ = std::fs::remove_dir_all(dir);
}

fn rig_stream(stream: Vec<u8>) -> Rig {
    rig(FakeRadio::with_stream(MODEL_A, stream), FIRST)
}

struct After(Rc<Cell<usize>>, usize);

impl Interrupt for After {
    fn interrupted(&mut self) -> bool {
        self.0.set(self.0.get() + 1);
        self.0.get() > self.1
    }
}

// REQ-9
#[test]
fn an_interrupt_ends_the_run_at_the_next_progress_point() {
    let mut interrupted = 0;
    for after in 0..40 {
        let rig = good_rig();
        let dir = scratch("interrupt");
        let mut handle = After(Rc::new(Cell::new(0)), after);
        let result = rig.run(true, &dir, Some(&mut handle));
        match result {
            Ok(_) => break,
            Err(e) => {
                interrupted += 1;
                assert_eq!(
                    e.driver_error().map(DriverError::code),
                    Some("interrupted"),
                    "{after}: {e}"
                );
                let entered = rig.count(0x01C5) == 1;
                assert_eq!(rig.count(0x01C6), usize::from(entered), "{after}");
                assert!(std::fs::read_dir(&dir).unwrap().next().is_none(), "{after}");
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
    assert!(interrupted >= 3);
    // with no handle the read completes
    let rig = good_rig();
    let dir = scratch("nohandle");
    assert!(rig.run(true, &dir, None).is_ok());
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-17
#[test]
fn errors_hold_no_image_or_stream_text() {
    let secret = "Synthetic Directory Radio";
    let hex: String = secret.bytes().map(|b| format!("{b:02x}")).collect();
    let dir = scratch("privacy");
    let mut texts = Vec::new();
    for (opcode, mode) in [
        (0x01C5, Fail::Status(1)),
        (0x01D3, Fail::Silent),
        (0x01C7, Fail::Cut),
        (0x01C6, Fail::Silent),
    ] {
        let mut radio = FakeRadio::with_stream(MODEL_A, file("image_a.stream"));
        radio.fail_at = Some(opcode);
        radio.mode = mode;
        let e = rig(radio, FIRST).run(true, &dir, None).unwrap_err();
        texts.push(format!("{e} {e:?}"));
    }
    texts.push(format!(
        "{:?}",
        check_stream(&file("image_table.stream")).unwrap_err()
    ));
    texts.push(format!(
        "{:?}",
        rig_stream(file("image_a.stream"))
            .run(true, &dir, None)
            .unwrap()
    ));
    for text in texts {
        assert!(
            !text.contains(secret) && !text.to_lowercase().contains(&hex),
            "{text}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-17 (H6.6). A limit of the kit: its discard window ends at the first empty packet, so old bytes behind an empty
// packet are not dropped and the first old answer is taken as the connect answer. The run still fails and gives no
// image, but only at the enter step: the enter frame was sent, so the kit's leave frame follows.
#[test]
fn old_bytes_behind_an_empty_packet_at_the_open_still_fail_the_run_and_no_image_is_given() {
    let rig = rig_with_stale_bytes(true, true);
    let dir = scratch("stale-empty");
    let e = rig.run(true, &dir, None).unwrap_err();
    assert!(e.driver_error().is_some(), "{e}");
    assert_eq!(rig.count(0x01C5), 1);
    assert_eq!(rig.count(0x01C6), 1);
    assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-14 (H6.10, H6.19): a match distance over the dictionary size of the header.
#[test]
fn a_match_distance_over_the_dictionary_gives_the_distance_error() {
    let stream = file("far_over_dictionary.stream");
    let e = unpack(&stream).unwrap_err();
    assert!(matches!(e, UnpackError::Distance), "{e}");
    assert!(check_stream(&stream).is_err());
}

/// A rig whose radio does not answer the leave frame (the radio still counts it).
fn rig_without_leave_answer(radio: FakeRadio) -> Rig {
    let fake = FakeUsb::new();
    fake.plug(VENDOR, FIRST, 512);
    let radio = Rc::new(RefCell::new(radio));
    fake.respond_with_steps(move |out| {
        let answers = radio.borrow_mut().respond(out);
        if opcode_of(out) == 0x01C6 {
            return Vec::new();
        }
        answers.into_iter().map(InStep::Packet).collect()
    });
    Rig { fake }
}

// REQ-2 (H4.7)
#[test]
fn a_leave_failure_does_not_replace_the_first_error() {
    let mut radio = FakeRadio::with_stream(MODEL_A, file("image_a.stream"));
    radio.fail_at = Some(0x01C7);
    radio.mode = Fail::Status(1);
    let rig = rig_without_leave_answer(radio);
    let dir = scratch("leave-attached");
    let e = rig.run(true, &dir, None).unwrap_err();
    let Some(DriverError::Left { error, .. }) = e.driver_error() else {
        panic!("{e}")
    };
    assert!(
        matches!(error.as_ref(), DriverError::MachineFailed { failure, .. } if failure.step == "block"),
        "{error}"
    );
    assert_eq!(
        e.driver_error()
            .and_then(DriverError::leave)
            .map(|l| l.name()),
        Some("unanswered")
    );
    assert!(e.to_string().contains("block"), "{e}");
    assert!(e.hints().contains(&OFF_ON_HINT));
    assert_eq!(rig.count(0x01C6), 1);
    let _ = std::fs::remove_dir_all(dir);
}

// REQ-2 (H4.7)
#[test]
fn a_late_answer_before_the_leave_answer_fails_the_read_with_one_leave_frame() {
    let mut radio = FakeRadio::with_stream(MODEL_A, file("image_a.stream"));
    radio.fail_at = Some(0x01C6);
    radio.mode = Fail::LateBeforeLeave;
    let rig = rig(radio, FIRST);
    let dir = scratch("late-leave");
    let e = rig.run(true, &dir, None).unwrap_err();
    assert!(e.driver_error().is_some(), "{e}");
    assert_eq!(rig.count(0x01C6), 1);
    assert_eq!(rig.count(0x01C5), 1);
    let _ = std::fs::remove_dir_all(dir);
}
