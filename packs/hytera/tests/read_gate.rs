//! Tests of the read allowlist and the gate (capability read-gate). Every frame is synthetic. A refused frame
//! never reaches the transport: the gate is asked first, and these tests ask it without any transport.

mod support;

use hydra_pack::proto::{self, gate_check};
use support::*;

const FIRST: u16 = 0x0A11;
const SECOND: u16 = 0x0A12;
const BOUND: u32 = 100_000;

/// Set the inner checksum, the outer length and the outer checksum of a frame after a change.
fn fix(frame: &mut [u8]) {
    if frame.len() > 19 {
        let n = u16::from_le_bytes([frame[15], frame[16]]) as usize;
        if 18 + n < frame.len() {
            let op = u16::from_le_bytes([frame[13], frame[14]]);
            frame[17 + n] = inner_sum(op, &frame[17..17 + n]);
        }
    }
    refresh(frame);
}

/// The ten approved entries, as one frame each.
fn allowed() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("connect", connect_request()),
        ("0205", request(0x0205, &[0])),
        ("0203", request(0x0203, &[0])),
        ("0201-00", request(0x0201, &[0])),
        ("0201-04", request(0x0201, &[4])),
        ("0201-09", request(0x0201, &[9])),
        ("01C5", request(0x01C5, &[0; 17])),
        ("01D3", request(0x01D3, &[0; 9])),
        ("01C7", block_request(4660, 256)),
        ("01C6", request(0x01C6, &[0])),
    ]
}

fn admitted(product: u16, frame: &[u8]) -> bool {
    gate_check(product, frame, Some(BOUND)).is_ok()
}

/// The payload bytes of a frame that an entry leaves free: the address and length of a block read.
fn is_free(name: &str, index: usize) -> bool {
    name == "01C7" && (23..29).contains(&index)
}

// REQ-10
#[test]
fn the_allowlist_holds_exactly_the_ten_entries_and_each_frame_is_admitted() {
    assert_eq!(proto::allowlist_entry_count(FIRST), 10);
    for (name, frame) in allowed() {
        gate_check(FIRST, &frame, Some(BOUND)).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

// REQ-10, REQ-19
#[test]
fn only_the_allowlisted_opcodes_pass_a_sweep_of_every_inner_opcode() {
    let payloads: [Vec<u8>; 6] = [vec![0], vec![4], vec![9], vec![0; 9], vec![0; 17], {
        let mut p = vec![0, 0, 0, 1, 0, 0];
        p.extend(4660u32.to_le_bytes());
        p.extend(256u16.to_le_bytes());
        p
    }];
    let mut passed = vec![];
    for op in 0..=0xFFFFu16 {
        for p in &payloads {
            if admitted(FIRST, &request(op, p)) {
                passed.push((op, p.len(), p[0]));
            }
        }
    }
    passed.sort();
    let expected = vec![
        (0x01C5, 17, 0),
        (0x01C6, 1, 0),
        (0x01C7, 12, 0),
        (0x01D3, 9, 0),
        (0x0201, 1, 0),
        (0x0201, 1, 4),
        (0x0201, 1, 9),
        (0x0203, 1, 0),
        (0x0205, 1, 0),
    ];
    assert_eq!(passed, expected);
}

// REQ-19
#[test]
fn only_the_right_outer_opcode_and_inner_type_pass() {
    let base = request(0x0205, &[0]);
    for v in 0..=255u8 {
        let mut p = base.clone();
        p[3] = v;
        fix(&mut p);
        assert_eq!(admitted(FIRST, &p), v == 0, "outer opcode {v:#04x}");
        let mut p = base.clone();
        p[12] = v;
        fix(&mut p);
        assert_eq!(admitted(FIRST, &p), v == 0x02, "inner type {v:#04x}");
    }
    // a connect packet with an inner frame behind it
    let mut p = connect_request();
    p.extend(&base[12..]);
    fix(&mut p);
    assert!(!admitted(FIRST, &p));
}

// REQ-19, REQ-13
#[test]
fn every_mode_and_every_byte_of_the_enter_and_prepare_frames_is_checked() {
    for mode in 0..=255u8 {
        let mut payload = [0u8; 17];
        payload[0] = mode;
        let r = gate_check(FIRST, &request(0x01C5, &payload), Some(BOUND));
        assert_eq!(r.is_ok(), mode == 0, "mode {mode}");
        if mode != 0 {
            let reason = r.unwrap_err().deny_reason().map(str::to_string);
            assert!(reason.is_some_and(|t| !t.is_empty()), "mode {mode}");
        }
    }
    for i in 1..17 {
        let mut payload = [0u8; 17];
        payload[i] = 1;
        assert!(!admitted(FIRST, &request(0x01C5, &payload)), "byte {i}");
    }
    for i in 0..9 {
        let mut payload = [0u8; 9];
        payload[i] = 1;
        assert!(!admitted(FIRST, &request(0x01D3, &payload)), "byte {i}");
    }
    // the selector of the block read, each byte changed
    for i in 0..6 {
        let mut p = block_request(4660, 256);
        p[17 + i] ^= 1;
        fix(&mut p);
        assert!(!admitted(FIRST, &p), "selector byte {i}");
    }
    // a 10-byte block payload
    let mut payload = vec![0, 0, 0, 1, 0, 0];
    payload.extend(4660u32.to_le_bytes());
    assert!(!admitted(FIRST, &request(0x01C7, &payload)));
}

// REQ-11, REQ-19
#[test]
fn a_changed_byte_a_wrong_checksum_or_trailing_bytes_are_refused() {
    for (name, frame) in allowed() {
        for i in 0..frame.len() {
            if is_free(name, i) {
                continue;
            }
            for fixed in [false, true] {
                let mut p = frame.clone();
                p[i] ^= 0x01;
                if fixed {
                    fix(&mut p);
                    // a changed checksum byte is a checksum change: fixing it gives the entry back
                    if p == frame {
                        continue;
                    }
                }
                assert!(!admitted(FIRST, &p), "{name} byte {i} fixed={fixed}");
            }
        }
        // one more byte, with and without the header made consistent
        let mut more = frame.clone();
        more.push(0);
        assert!(!admitted(FIRST, &more), "{name} +1 raw");
        fix(&mut more);
        assert!(!admitted(FIRST, &more), "{name} +1 fixed");
        // a second frame behind the first
        let mut two = frame.clone();
        two.extend(&frame);
        assert!(!admitted(FIRST, &two), "{name} x2 raw");
        fix(&mut two);
        assert!(!admitted(FIRST, &two), "{name} x2 fixed");
        // a cut frame
        assert!(!admitted(FIRST, &frame[..frame.len() - 1]), "{name} cut");
        assert!(!admitted(FIRST, &[]), "empty");
    }
}

// REQ-12
#[test]
fn the_block_read_is_bound_by_the_session() {
    let ask = |a: u32, l: u16, b: Option<u32>| gate_check(FIRST, &block_request(a, l), b).is_ok();
    assert!(ask(BOUND - 1500, 1500, Some(BOUND)), "ends on the bound");
    assert!(!ask(BOUND - 1499, 1500, Some(BOUND)), "ends one after");
    assert!(ask(0, 1, Some(1)));
    assert!(!ask(0, 0, Some(BOUND)), "length 0");
    assert!(!ask(0, 1501, Some(BOUND)), "length 1501");
    assert!(ask(0, 1500, Some(BOUND)));
    assert!(!ask(0xFFFF_FF00, 256, Some(u32::MAX)), "wrap");
    assert!(!ask(u32::MAX, 1, Some(u32::MAX)), "wrap at the top");
    assert!(!ask(0, 16, None), "no bound, no block read");
    // connect and identity need no bound
    for (name, frame) in allowed().into_iter().take(6) {
        gate_check(FIRST, &frame, None).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

/// The opcodes of the deny entries, written out from the requirement.
fn denied() -> Vec<u16> {
    let ranges: &[(u16, u16)] = &[
        (0x01C8, 0x01C8),
        (0x01CF, 0x01CF),
        (0x0C01, 0x0C01),
        (0x0210, 0x0210),
        (0x020E, 0x020E),
        (0x01C3, 0x01C4),
        (0x02E1, 0x02E1),
        (0x01D1, 0x01D1),
        (0x012A, 0x012A),
        (0x0421, 0x0421),
        (0x00F1, 0x00F1),
        (0x0A66, 0x0A66),
        (0x0213, 0x0213),
        (0x0219, 0x0219),
        (0x0230, 0x0236),
        (0x0915, 0x0915),
        (0x0345, 0x0345),
        (0x01C2, 0x01C2),
        (0x0218, 0x0218),
        (0x0220, 0x0220),
        (0x0240, 0x0240),
        (0x0342, 0x0344),
        (0x0346, 0x0348),
        (0x034A, 0x034C),
        (0x034F, 0x034F),
        (0x0041, 0x0041),
        (0x0043, 0x0046),
        (0x00C4, 0x00C4),
        (0x0139, 0x0139),
        (0x0411, 0x0411),
        (0x0456, 0x0458),
        (0x0833, 0x0835),
        (0x0841, 0x0842),
        (0x0846, 0x0846),
        (0x084C, 0x084C),
        (0x0850, 0x0853),
        (0x0855, 0x0855),
        (0x00C0, 0x00C0),
        (0x00CA, 0x00CC),
        (0x00DF, 0x00DF),
        (0x00EE, 0x00EE),
        (0x0419, 0x0419),
        (0x041D, 0x041D),
        (0x0451, 0x0451),
        (0x0849, 0x084B),
        (0x0C10, 0x0C10),
        (0x10C9, 0x10C9),
        (0x1132, 0x1132),
        (0x1136, 0x1136),
        (0x1847, 0x1847),
        (0x1A00, 0x1A00),
        (0x1B00, 0x1B00),
        (0x0004, 0x0004),
        (0x00E7, 0x00E7),
        (0x00ED, 0x00ED),
        (0x0131, 0x0131),
        (0x0134, 0x0135),
        (0x0450, 0x0450),
        (0x0452, 0x0452),
        (0x0B04, 0x0B04),
        (0x10C7, 0x10C7),
        (0x01C9, 0x01CD),
        (0x01D0, 0x01D0),
        (0x0081, 0x0081),
        (0x012B, 0x012B),
        (0x021C, 0x021C),
    ];
    ranges.iter().flat_map(|(a, b)| *a..=*b).collect()
}

// REQ-13
#[test]
fn each_deny_entry_refuses_a_frame_and_names_its_reason() {
    for op in denied() {
        for p in [vec![0u8], vec![0; 4]] {
            let err = gate_check(FIRST, &request(op, &p), Some(BOUND)).unwrap_err();
            let reason = err
                .deny_reason()
                .unwrap_or_else(|| panic!("{op:04X}: {err}"));
            assert!(!reason.is_empty(), "{op:04X}");
            assert!(err.to_string().contains(reason), "{op:04X}: {err}");
        }
    }
    // the envelope entries
    let mut p = request(0x0205, &[0]);
    p[3] = 0x10;
    fix(&mut p);
    assert!(gate_check(FIRST, &p, None)
        .unwrap_err()
        .deny_reason()
        .is_some());
    let mut p = request(0x0205, &[0]);
    p[12] = 0x01;
    fix(&mut p);
    assert!(gate_check(FIRST, &p, None)
        .unwrap_err()
        .deny_reason()
        .is_some());
    assert!(gate_check(FIRST, &request(0x8205, &[0]), None)
        .unwrap_err()
        .deny_reason()
        .is_some());
    assert!(gate_check(FIRST, &[0x00, 0x01, 0x02], None)
        .unwrap_err()
        .deny_reason()
        .is_some());
}

// REQ-13
#[test]
fn no_deny_entry_matches_an_allowlisted_frame_and_unlisted_opcodes_are_refused() {
    let denied = denied();
    for (name, frame) in allowed() {
        assert!(gate_check(FIRST, &frame, Some(BOUND)).is_ok(), "{name}");
        let op = opcode_of(&frame);
        assert!(!denied.contains(&op), "{name}");
    }
    // an opcode that no list names, and the stays-out entries
    for op in [0x0123u16, 0x7777, 0x0A67] {
        assert!(!denied.contains(&op));
        assert!(
            gate_check(FIRST, &request(op, &[0]), None).is_err(),
            "{op:04X}"
        );
    }
    assert!(!admitted(FIRST, &request(0x0201, &[18])));
    // no admitted 0x01C5 frame has a mode other than 0
    for mode in 1..=255u8 {
        let mut payload = [0u8; 17];
        payload[0] = mode;
        assert!(!admitted(FIRST, &request(0x01C5, &payload)));
    }
}

// REQ-15
#[test]
fn the_second_platform_gets_its_six_frames_and_no_read_mode() {
    assert_eq!(proto::allowlist_entry_count(SECOND), 6);
    for (name, frame) in allowed().into_iter().take(6) {
        gate_check(SECOND, &frame, None).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    for (name, frame) in allowed().into_iter().skip(6) {
        assert!(gate_check(SECOND, &frame, Some(BOUND)).is_err(), "{name}");
    }
}

// REQ-15, REQ-17
#[test]
fn an_unlisted_device_and_the_loader_device_get_no_frame() {
    for product in [0x0A21u16, 0x1234, 0x0000, 0xFFFF] {
        for (name, frame) in allowed() {
            assert!(
                gate_check(product, &frame, Some(BOUND)).is_err(),
                "{product:04X} {name}"
            );
        }
    }
}

// REQ-14
#[test]
fn no_run_time_option_and_no_write_path_exist() {
    let value = hydra_pack::spec().dictionary("protocol.json").unwrap();
    match value.get("write_set") {
        None => {}
        Some(w) => assert!(w.as_array().is_some_and(|a| a.is_empty()) || w.is_null()),
    }
    let text = value.to_string();
    assert!(!text.contains("opt_in"), "a write opt-in is declared");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/proto");
    let mut files = vec![dir];
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else if path.extension().is_some_and(|e| e == "rs") {
            let source = std::fs::read_to_string(&path).unwrap();
            for banned in ["env::var", "std::env", "nusb", "bulk_out", ".send("] {
                assert!(!source.contains(banned), "{} uses {banned}", path.display());
            }
        }
    }
}

/// The pack's declaration under a gate of the identify step: the kit's empty session, with no target and no bound. The
/// test gate has the pack's declaration and its refinement name; the frames of the tests carry correct checksums.
struct IdentifyGate;

impl rigpack_proto::gate::GatePack for IdentifyGate {
    const ID: &'static str = "hydra.hytera.identify-test";
    const PROTOCOL: &'static str = include_str!("../spec/protocol.json");
    const REFINEMENTS: &'static [rigpack_proto::gate::Refinement] =
        &[rigpack_proto::gate::Refinement {
            name: "envelope_checksums",
            accepts: |_| true,
        }];
    const RESOLVERS: &'static [rigpack_proto::write_policy::Resolver] = &[];
}

// REQ-2 (H4.6)
#[test]
fn the_gate_of_the_identify_step_has_no_target_and_only_the_fixed_machine_keeps_the_read_frames_away(
) {
    use rigpack_proto::gate::{Gate, GatePath, Session};
    let gate = Gate::<IdentifyGate>::new(GatePath::Read, &Session::default())
        .expect("the gate of an empty session loads");
    let ok = |frame: &[u8]| gate.check(frame).is_ok();
    // no target: the enter, prepare and leave frames pass for a device of product id 0x0A12 too
    for (name, frame) in allowed().into_iter().skip(6) {
        if name == "01C7" {
            assert!(!ok(&frame), "a block read needs the session bound");
        } else {
            assert!(ok(&frame), "{name}");
        }
    }
    for (name, frame) in allowed().into_iter().take(6) {
        assert!(ok(&frame), "{name}");
    }
    // every frame outside the ten entries is refused
    for opcode in [0x01C8u16, 0x0100, 0x01C4, 0x0204, 0x8000] {
        assert!(!ok(&request(opcode, &[0])), "{opcode:#06x}");
    }
    assert!(!ok(&request(0x01C5, &[1; 17])));
    // the declared identify sequence sends none of these frames
    let fake = rigpack_io::usb::fake::FakeUsb::new();
    fake.plug(0x238B, SECOND, 512);
    let radio = std::rc::Rc::new(std::cell::RefCell::new(FakeRadio::good()));
    fake.respond_with_steps(move |out| {
        radio
            .borrow_mut()
            .respond(out)
            .into_iter()
            .map(rigpack_io::usb::fake::InStep::Packet)
            .collect()
    });
    struct NoWait;
    impl rigpack_io::Clock for NoWait {
        fn sleep(&mut self, _ms: u64) {}
    }
    let mut opener = fake.opener(hydra_pack::usb_settings().clone(), Box::new(NoWait));
    hydra_pack::identity::identify(&mut opener, &mut NoWait).expect("the identify run is good");
    let sent: Vec<u16> = fake.outs().iter().map(|(_, b)| opcode_of(b)).collect();
    assert_eq!(sent, [0xFE, 0x0205, 0x0203, 0x0201, 0x0201, 0x0201]);
}
