//! Tests of the identify run (capability radio-identity). Every device and every radio is synthetic: the kit's fake
//! USB and the fake radio of `support`. No test opens a real device.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use hydra_pack::identity::{
    decide_family, describe, family_of, identify, model_status, model_status_in, Confidence,
    Family, FamilyPattern, Field, ModelStatus, RadioIdentity, Verdict, FAMILY_PATTERNS,
};
use hydra_pack::proto::{
    allowlist_entry_count, connect_request, data_request, gate_check, Refusal,
};
use hydra_pack::usb_settings;
use rigpack_io::usb::fake::{FakeUsb, InStep};
use rigpack_io::{Clock, DriverError};
use support::{markers, Fail, FakeRadio};

const VENDOR: u16 = 0x238B;
const FIRST: u16 = 0x0A11;
const SECOND: u16 = 0x0A12;

/// A clock that does not wait.
struct NoWait;

impl Clock for NoWait {
    fn sleep(&mut self, _ms: u64) {}
}

struct Run {
    result: Result<RadioIdentity, DriverError>,
    outs: Vec<Vec<u8>>,
    radio: Rc<RefCell<FakeRadio>>,
}

fn plug(radio: FakeRadio, product: u16) -> (FakeUsb, Rc<RefCell<FakeRadio>>) {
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
    (fake, radio)
}

fn run_on(fake: &FakeUsb, radio: Rc<RefCell<FakeRadio>>) -> Run {
    let mut opener = fake.opener(usb_settings().clone(), Box::new(NoWait));
    let result = identify(&mut opener, &mut NoWait);
    let outs = fake.outs().into_iter().map(|(_, bytes)| bytes).collect();
    Run {
        result,
        outs,
        radio,
    }
}

fn run(radio: FakeRadio, product: u16) -> Run {
    let (fake, radio) = plug(radio, product);
    run_on(&fake, radio)
}

fn good_frames() -> Vec<Vec<u8>> {
    vec![
        support::connect_request(),
        support::request(0x0205, &[0]),
        support::request(0x0203, &[0]),
        support::request(0x0201, &[0]),
        support::request(0x0201, &[4]),
        support::request(0x0201, &[9]),
    ]
}

// REQ-1
#[test]
fn the_identify_run_sends_exactly_the_six_allowlisted_frames() {
    for product in [FIRST, SECOND] {
        let run = run(FakeRadio::good(), product);
        run.result.as_ref().expect("a good run gives an identity");
        assert_eq!(run.outs, good_frames(), "product {product:#06x}");
        for frame in &run.outs {
            gate_check(product, frame, None).expect("the gate admits the frame");
        }
    }
}

// REQ-1
#[test]
fn the_builders_of_the_pack_give_the_same_six_frames() {
    let built = [
        connect_request(),
        data_request(0x0205, &[0]),
        data_request(0x0203, &[0]),
        data_request(0x0201, &[0]),
        data_request(0x0201, &[4]),
        data_request(0x0201, &[9]),
    ];
    assert_eq!(built.to_vec(), good_frames());
    assert_eq!(allowlist_entry_count(FIRST), 10);
    assert_eq!(allowlist_entry_count(SECOND), 6);
}

// REQ-1, REQ-5
#[test]
fn a_good_run_returns_exactly_the_four_values() {
    let run = run(FakeRadio::good(), FIRST);
    let identity = run.result.unwrap();
    assert_eq!(
        identity,
        RadioIdentity {
            model: support::MODEL.to_string(),
            firmware: None,
            family: Family::NotKnown,
            model_status: ModelStatus::Unknown,
        }
    );
}

fn failure_modes(data_step: bool) -> Vec<Fail> {
    let mut modes = vec![
        Fail::Silent,
        Fail::OuterChecksum,
        Fail::Cut,
        Fail::TooLong,
        Fail::ExtraBytes,
        Fail::Disconnect,
    ];
    if data_step {
        modes.extend([
            Fail::Late,
            Fail::WrongNumber(1000),
            Fail::WrongOpcode,
            Fail::InnerChecksum,
            Fail::Status(7),
            Fail::NotSupported,
        ]);
    }
    modes
}

// REQ-2, REQ-10
#[test]
fn every_failure_ends_the_run_at_its_step_with_no_identity_and_no_later_frame() {
    let steps = [
        (0xFE_u16, "connect", 1_usize),
        (0x0205, "query_block", 2),
        (0x0203, "query_model", 3),
        (0x0201, "query_string", 4),
    ];
    for (opcode, name, sent) in steps {
        for mode in failure_modes(opcode != 0xFE) {
            let run = run(FakeRadio::failing(opcode, mode), FIRST);
            let error = run
                .result
                .expect_err(&format!("{name} with {mode:?} must fail"));
            let text = error.to_string();
            assert!(text.contains(name), "{name} {mode:?}: {text}");
            let reason = match mode {
                Fail::OuterChecksum | Fail::InnerChecksum => Some("checksum in step"),
                Fail::Status(_) | Fail::NotSupported => Some("nak in step"),
                _ => None,
            };
            if let Some(reason) = reason {
                assert!(text.contains(reason), "{name} {mode:?}: {text}");
            }
            assert_eq!(run.outs.len(), sent, "{name} {mode:?}: frames sent");
            assert_eq!(run.outs, good_frames()[..sent].to_vec(), "{name} {mode:?}");
            // each frame at most once
            for (i, frame) in run.outs.iter().enumerate() {
                assert_eq!(run.outs.iter().filter(|f| *f == frame).count(), 1, "{i}");
            }
        }
    }
}

// REQ-10
#[test]
fn a_status_error_names_the_step_and_shows_no_status_number() {
    let run = run(FakeRadio::failing(0x0205, Fail::Status(123)), FIRST);
    let text = run.result.unwrap_err().to_string();
    assert!(text.contains("query_block"), "{text}");
    assert!(!text.contains("123"), "{text}");
    assert!(!text.to_lowercase().contains("status"), "{text}");
}

// REQ-2, REQ-10
#[test]
fn a_stale_answer_at_open_ends_the_run_with_no_identity() {
    let (fake, radio) = plug(FakeRadio::good(), FIRST);
    // an answer that is already in the buffer when the device opens
    fake.push_in(InStep::Packet(support::answer(0x0205, &[0; 40], 1)));
    let run = run_on(&fake, radio);
    assert!(run.result.is_err(), "{:?}", run.result);
}

// REQ-2, REQ-10
#[test]
fn an_answer_with_extra_bytes_ends_the_run_with_no_identity() {
    let run = run(FakeRadio::failing(0x0203, Fail::ExtraBytes), SECOND);
    assert!(run.result.is_err());
    assert_eq!(run.outs.len(), 3);
    let _ = &run.radio;
}

// REQ-6
#[test]
fn a_bad_model_text_ends_the_run_at_query_model_with_an_unexpected_answer() {
    let mut texts: Vec<FakeRadio> = vec![
        FakeRadio::with_model(""),
        FakeRadio::with_model("AB\u{7}CD"),
        FakeRadio::with_model("AB\tCD"),
        FakeRadio::with_model("Modell ä-1"),
    ];
    let mut surrogate = FakeRadio::good();
    surrogate.model_units = vec![0x41, 0xD800, 0x42];
    texts.push(surrogate);
    for radio in texts {
        let run = run(radio, FIRST);
        let text = run.result.unwrap_err().to_string();
        assert!(text.contains("query_model"), "{text}");
        assert!(text.contains("unexpected-answer"), "{text}");
        assert_eq!(run.outs.len(), 3);
    }
}

// REQ-6
#[test]
fn a_good_model_text_is_returned_exactly() {
    for text in ["SYN-TEST", "X", "Model a-1 ~"] {
        let identity = run(FakeRadio::with_model(text), FIRST).result.unwrap();
        assert_eq!(identity.model, text);
    }
}

// REQ-5, REQ-6
#[test]
fn string_answers_never_give_a_firmware_and_never_end_the_run() {
    let cases: Vec<Vec<u16>> = vec![
        vec![],
        vec![0x41, 0xD800],
        vec![0x41, 0x0007],
        "V1.2.3".encode_utf16().collect(),
    ];
    for units in cases {
        let mut radio = FakeRadio::good();
        radio.string_units = units;
        let identity = run(radio, FIRST).result.unwrap();
        assert_eq!(identity.firmware, None);
    }
}

// REQ-7
#[test]
fn the_family_follows_the_patterns_and_nothing_else() {
    let list = [
        FamilyPattern {
            field: Field::Model,
            prefix: "AA-",
            verdict: Verdict::First,
            confidence: Confidence::Unconfirmed,
            source: "synthetic",
        },
        FamilyPattern {
            field: Field::Model,
            prefix: "AA-X",
            verdict: Verdict::NotFirst,
            confidence: Confidence::Unconfirmed,
            source: "synthetic",
        },
    ];
    assert_eq!(decide_family(&list, "AA-1", None), Family::First);
    assert_eq!(decide_family(&list, "BB-1", None), Family::NotKnown);
    assert_eq!(decide_family(&list, "AA-X1", None), Family::NotKnown);
}

// REQ-7
#[test]
fn the_declared_patterns_decide_the_first_family_by_its_two_prefixes() {
    assert_eq!(FAMILY_PATTERNS.len(), 2);
    for p in FAMILY_PATTERNS {
        assert_eq!(p.confidence, Confidence::Confirmed);
        assert_eq!(p.source, "radio");
        let text = format!("{}SYNTH", p.prefix);
        assert_eq!(family_of(&text, None), Family::First, "{text}");
    }
    let prefix = FAMILY_PATTERNS[0].prefix;
    let cut = &prefix[..prefix.len() - 1];
    let others = [
        String::new(),
        format!("ZZ{prefix}"),
        cut.to_string(),
        format!("x{prefix}1"),
        prefix.to_lowercase(),
        support::MODEL.to_string(),
    ];
    for other in others {
        assert_eq!(family_of(&other, None), Family::NotKnown, "{other}");
    }
}

// REQ-7
#[test]
fn the_product_id_does_not_change_the_family() {
    let model = format!("{}SYNTH", FAMILY_PATTERNS[0].prefix);
    let a = run(FakeRadio::with_model(&model), FIRST).result.unwrap();
    let b = run(FakeRadio::with_model(&model), SECOND).result.unwrap();
    assert_eq!(a.family, Family::First);
    assert_eq!(a, b);
}

// REQ-7
#[test]
fn the_family_code_holds_no_global_mutable_state() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/identity");
    for entry in std::fs::read_dir(dir).unwrap() {
        let source = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        let code = source.split("#[cfg(test)]").next().unwrap();
        for banned in [
            "static mut",
            "Mutex",
            "RwLock",
            "OnceLock",
            "thread_local",
            "Atomic",
            "RefCell",
            "lazy_static",
        ] {
            assert!(!code.contains(banned), "the identity module uses {banned}");
        }
    }
}

fn synthetic_spec(models: &str) -> rigpack_codec::Spec {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let read = |name: &str| -> &'static str {
        let text = std::fs::read_to_string(format!("{manifest}/spec/{name}")).unwrap();
        Box::leak(text.into_boxed_str())
    };
    let version: &'static str = Box::leak(
        format!(
            r#"{{"spec_version":"0.1.0","schema_version":"1.0.0","date":"2026-12-26","radios":["a","b"],"models":{models}}}"#
        )
        .into_boxed_str(),
    );
    let files: &'static [(&'static str, &'static str)] = Box::leak(Box::new([
        ("fields.json", read("fields.json")),
        ("version.json", version),
        ("protocol.json", read("protocol.json")),
    ]));
    rigpack_codec::Spec::new(files).expect("the synthetic spec is valid")
}

// REQ-8
#[test]
fn the_status_comes_from_the_models_list_by_an_exact_compare() {
    let spec =
        synthetic_spec(r#"[{"code":"SYN-1","verified":true},{"code":"SYN-2","verified":false}]"#);
    assert_eq!(model_status_in(&spec, "SYN-1"), ModelStatus::Verified);
    assert_eq!(model_status_in(&spec, "SYN-2"), ModelStatus::Unverified);
    for other in ["SYN-3", "SYN-", "syn-1", "SYN-1 ", ""] {
        assert_eq!(
            model_status_in(&spec, other),
            ModelStatus::Unknown,
            "{other}"
        );
    }
}

// REQ-8
#[test]
fn the_pack_lists_two_models_as_verified_and_every_other_is_unknown() {
    const LISTED: [&str; 2] = [
        "HP785-000G0000-MB00DC-Uv-0-G",
        "HM785-000G000D-0B00DC-Uv-H-K",
    ];
    let declared =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/spec/version.json")).unwrap();
    assert_eq!(declared.matches("\"code\"").count(), 2);
    assert_eq!(declared.matches("\"verified\": true").count(), 2);
    assert!(declared.find(LISTED[0]).unwrap() < declared.find(LISTED[1]).unwrap());
    for listed in LISTED {
        assert_eq!(model_status(listed), ModelStatus::Verified);
        assert_eq!(model_status(listed).name(), "verified");
    }
    let mut others: Vec<String> = FAMILY_PATTERNS
        .iter()
        .map(|p| p.prefix.to_string())
        .collect();
    others.extend(["SYN-1".to_string(), support::MODEL.to_string()]);
    for listed in LISTED {
        others.extend([
            listed.replace("785", "786"),
            listed[..listed.len() - 1].to_string(),
            format!("{listed}X"),
            format!("{listed} "),
            listed.to_lowercase(),
            listed.to_uppercase().replace("UV", "uV"),
        ]);
    }
    for model in others {
        assert_eq!(model_status(&model), ModelStatus::Unknown, "{model}");
    }
    let identity = run(FakeRadio::good(), FIRST).result.unwrap();
    assert_eq!(identity.model_status, ModelStatus::Unknown);
}

// REQ-9
fn b64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().fold(0u32, |n, b| (n << 8) | u32::from(*b)) << (8 * (3 - chunk.len()));
        for i in 0..=chunk.len() {
            out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

/// Every form in which a planted marker could show: text, hex in both cases, and base64 at each alignment.
fn forms(marker: &[u8]) -> Vec<String> {
    let hex: String = marker.iter().map(|b| format!("{b:02x}")).collect();
    let mut forms = vec![
        String::from_utf8_lossy(marker).to_string(),
        hex.clone(),
        hex.to_uppercase(),
    ];
    if marker.len() >= 12 {
        for shift in 0..3 {
            let mut data = vec![0u8; shift];
            data.extend(marker);
            let text = b64(&data);
            forms.push(text[4..text.len() - 4].to_string());
        }
    }
    forms
}

fn assert_no_marker(text: &str) {
    for marker in markers() {
        for form in forms(marker) {
            assert!(!text.contains(&form), "a private value shows in: {text}");
        }
    }
}

// REQ-9
#[test]
fn no_private_value_reaches_a_result_an_error_or_a_debug_text() {
    let good = run(FakeRadio::planted(), FIRST);
    let identity = good.result.unwrap();
    assert_no_marker(&format!("{identity:?} {identity:#?}"));
    let frames: String = good
        .outs
        .iter()
        .map(|f| format!("{f:?}"))
        .collect::<Vec<_>>()
        .join(" ");
    assert_no_marker(&frames);

    for opcode in [0xFE_u16, 0x0205, 0x0203, 0x0201] {
        for mode in failure_modes(opcode != 0xFE) {
            let mut radio = FakeRadio::failing(opcode, mode);
            radio.plant = true;
            let error = run(radio, SECOND).result.unwrap_err();
            assert_no_marker(&format!("{error} {error:?} {error:#?}"));
        }
    }
    // a bad model text with planted values around it
    let mut radio = FakeRadio::planted();
    radio.model_units = vec![0x41, 0x0007];
    let error = run(radio, FIRST).result.unwrap_err();
    assert_no_marker(&format!("{error} {error:?}"));
}

// REQ-9
#[test]
fn the_planted_markers_are_in_the_answers_the_radio_sends() {
    // the check above is only worth something when the answers hold the markers
    let mut radio = FakeRadio::planted();
    let mut seen = Vec::new();
    for request in good_frames() {
        for transfer in radio.respond(&request) {
            seen.extend(transfer);
        }
    }
    for marker in markers() {
        assert!(
            seen.windows(marker.len()).any(|w| w == marker),
            "{}",
            String::from_utf8_lossy(marker)
        );
    }
}

// REQ-4, REQ-11
#[test]
fn a_frame_outside_the_allowlist_is_refused_and_a_refusal_has_a_reason() {
    for frame in [
        data_request(0x01C6, &[1]),
        data_request(0x0205, &[1]),
        data_request(0x01C5, &[1; 17]),
        data_request(0x0100, &[0]),
    ] {
        let refusal: Refusal = gate_check(FIRST, &frame, None).unwrap_err();
        assert!(refusal.to_string().contains("refused"));
    }
    // the identify frames are admitted for both ids, and for no other id
    for frame in good_frames() {
        gate_check(FIRST, &frame, None).unwrap();
        gate_check(SECOND, &frame, None).unwrap();
        assert!(gate_check(0x0A21, &frame, None).is_err());
    }
}

// REQ-11
#[test]
fn the_write_set_stays_empty_and_the_run_has_no_option() {
    let value = hydra_pack::spec().dictionary("protocol.json").unwrap();
    match value.get("write_set") {
        None => {}
        Some(w) => assert!(w.is_null() || w.as_array().is_some_and(|a| a.is_empty())),
    }
    // the only public function of the identify run takes an opener and a clock, nothing else
    let _: fn(
        &mut dyn rigpack_io::PacketOpener,
        &mut dyn Clock,
    ) -> Result<RadioIdentity, DriverError> = identify;
}

// REQ-3
#[test]
fn no_public_item_names_the_driver_pack_or_the_gate_type() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![dir];
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else if path.extension().is_some_and(|e| e == "rs") {
            let source = std::fs::read_to_string(&path).unwrap();
            for line in source.lines() {
                let public =
                    line.trim_start().starts_with("pub ") && !line.trim_start().starts_with("pub(");
                if public {
                    assert!(
                        !line.contains("DriverPack") && !line.contains("HyteraGate"),
                        "{}: {line}",
                        path.display()
                    );
                }
            }
        }
    }
}

// REQ-12
#[test]
fn the_opener_refuses_with_its_reason_and_no_frame() {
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
        let mut opener = fake.opener(usb_settings().clone(), Box::new(NoWait));
        let result = identify(&mut opener, &mut NoWait);
        let error = result.expect_err(name);
        assert!(!error.to_string().is_empty(), "{name}");
        assert!(fake.outs().is_empty(), "{name}: a frame was sent");
    }
}

// REQ-1
#[test]
fn a_bad_firmware_text_is_not_known() {
    let identity = rigpack_proto::Identity {
        model: "M".to_string(),
        firmware: String::new(),
        size: 0,
    };
    assert_eq!(describe(&identity).firmware, None);
    for bad in ["F\u{7}1", "Fä1"] {
        let identity = rigpack_proto::Identity {
            firmware: bad.to_string(),
            ..identity.clone()
        };
        assert_eq!(describe(&identity).firmware, None, "{bad:?}");
    }
    let identity = rigpack_proto::Identity {
        firmware: "F1".to_string(),
        ..identity
    };
    assert_eq!(describe(&identity).firmware.as_deref(), Some("F1"));
}
