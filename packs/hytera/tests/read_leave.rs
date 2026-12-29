//! Tests of the step timeouts, the block retry and the leave step as the pack declares them (capabilities
//! frame-protocol and read-gate). The pack holds no session loop: the kit's prepared read runs the steps. These
//! tests read the declaration and use no device.

mod support;

use hydra_pack::{proto, spec};

fn declaration() -> String {
    spec().dictionary("protocol.json").unwrap().to_string()
}

// REQ-2
#[test]
fn the_placeholders_are_gone_and_the_declaration_loads() {
    let _ = rigpack_proto::Protocol::from_spec(spec()).expect("the declaration loads");
    let value = spec().dictionary("protocol.json").unwrap();
    assert!(!declaration().contains("placeholder"));
    assert!(!value["framings"].as_array().unwrap().is_empty());
    assert!(!value["steps"].as_array().unwrap().is_empty());
    assert!(!value["sequences"].as_array().unwrap().is_empty());
    assert_eq!(value["schema_version"], "1.3.0");
}

// REQ-8
#[test]
fn each_step_has_its_timeout() {
    let value = spec().dictionary("protocol.json").unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for step in value["steps"].as_array().unwrap() {
        let key = step["key"].as_str().unwrap();
        let ms = step["timeout_ms"].as_u64().unwrap();
        let (group, want) = if key.contains("prepare") {
            ("prepare", 30_000)
        } else if key.contains("connect") {
            ("connect", 3000)
        } else if key.contains("enter") {
            ("enter", 3000)
        } else if key.contains("leave") {
            ("leave", 3000)
        } else if key.contains("block") {
            ("block", 3000)
        } else {
            ("identity", 3000)
        };
        assert_eq!(ms, want, "step {key}");
        seen.insert(group);
    }
    for group in ["connect", "identity", "enter", "prepare", "block", "leave"] {
        assert!(seen.contains(group), "no step for {group}");
    }
}

// REQ-6
#[test]
fn the_declaration_has_the_connect_step_and_the_discard_window() {
    let value = spec().dictionary("protocol.json").unwrap();
    let read = &value["prepared_read"];
    assert_eq!(read["connect_step"], "connect");
    assert_eq!(read["discard_ms"], 50);
    assert!(!value["usb"]["reset_on_start"].as_bool().unwrap_or(false));
}

// REQ-8
#[test]
fn the_block_retry_is_limit_2_pause_50_window_50() {
    let text = declaration();
    let start = text
        .find("\"block_retry\":{")
        .expect("block_retry is declared");
    let object = &text[start..start + text[start..].find('}').unwrap()];
    for member in ["\"limit\":2", "\"pause_ms\":50", "\"window_ms\":50"] {
        assert!(object.contains(member), "{member} missing in {object}");
    }
}

// REQ-16
#[test]
fn the_read_is_declared_with_the_kits_prepared_read_members() {
    let text = declaration();
    assert!(text.contains("\"prepared_read\""));
    for member in ["\"enter\"", "\"leave\"", "\"block_retry\""] {
        assert!(text.contains(member), "{member} is not declared");
    }
}

// REQ-16
#[test]
fn the_proto_module_has_no_session_loop_of_its_own() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/proto");
    let mut files = vec![dir];
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else if path.extension().is_some_and(|e| e == "rs") {
            let source = std::fs::read_to_string(&path).unwrap();
            for banned in ["thread::sleep", "Instant::now", "reconnect", "UsbOpener"] {
                assert!(!source.contains(banned), "{} uses {banned}", path.display());
            }
        }
    }
}

// REQ-16
#[test]
fn the_enter_hint_says_to_switch_the_radio_off_and_on() {
    assert!(proto::LOST_ENTER_HINT.contains("off and on"));
}

// The declared read, run through the kit's prepared-read machine with the pack's hooks and the fake radio. The
// kit's session core sends the leave frame after a failure; it is outside the pack, so these tests check what the
// pack gives it: the mode the machine reports, the leave frame and the leave-answer check.

use std::cell::RefCell;
use std::rc::Rc;

use hydra_pack::proto::{AnswerChecker, Step};
use rigpack_proto::{
    Action, AnswerError as KitError, Machine, Mode, Outcome, PreparedHooks, PreparedRead, Reason,
};
use support::{opcode_of, Fail, FakeRadio, STREAM_LENGTH};

struct Hooks(Rc<RefCell<AnswerChecker>>);

fn kit_error(e: proto::AnswerError) -> KitError {
    if e.may_retry() {
        KitError::Checksum
    } else {
        KitError::Unexpected
    }
}

impl PreparedHooks for Hooks {
    fn prepare_frame(&self) -> Vec<u8> {
        proto::data_request(0x01D3, &[0; 9])
    }
    fn prepare_answer(&self, frame: &[u8]) -> Result<Vec<u8>, KitError> {
        self.0.borrow_mut().check(frame).map_err(kit_error)
    }
    fn block_frame(&self, address: u32, length: usize) -> Vec<u8> {
        proto::block_request(address, length as u16)
    }
    fn block_answer(&self, _: u32, _: usize, frame: &[u8]) -> Result<Vec<u8>, KitError> {
        let payload = self.0.borrow_mut().check(frame).map_err(kit_error)?;
        Ok(payload[13..].to_vec())
    }
    fn connect_frame(&self) -> Option<Vec<u8>> {
        Some(proto::connect_request())
    }
    fn connect_answer(&self, frame: &[u8]) -> Result<(), KitError> {
        self.0
            .borrow_mut()
            .check(frame)
            .map(|_| ())
            .map_err(kit_error)
    }
    fn enter_frame(&self) -> Option<Vec<u8>> {
        Some(proto::data_request(0x01C5, &[0; 17]))
    }
    fn enter_answer(&self, frame: &[u8]) -> Result<(), KitError> {
        self.0
            .borrow_mut()
            .check(frame)
            .map(|_| ())
            .map_err(kit_error)
    }
    fn leave_frame(&self) -> Option<Vec<u8>> {
        Some(proto::data_request(0x01C6, &[0]))
    }
    fn leave_answer(&self, frame: &[u8]) -> Result<(), KitError> {
        let mut checker = AnswerChecker::new();
        checker.expect(Step::Leave, &proto::data_request(0x01C6, &[0]));
        checker.check(frame).map(|_| ()).map_err(kit_error)
    }
}

type Checker = Rc<RefCell<AnswerChecker>>;

fn machine() -> (PreparedRead<Hooks>, Checker) {
    let protocol = rigpack_proto::Protocol::from_spec(spec()).unwrap();
    let checker = Rc::new(RefCell::new(AnswerChecker::new()));
    (
        PreparedRead::read(&protocol, Hooks(checker.clone())).unwrap(),
        checker,
    )
}

fn step_of(request: &[u8]) -> Step {
    match opcode_of(request) {
        0xFE => Step::Connect,
        0x01C5 => Step::Enter,
        0x01D3 => Step::Prepare,
        0x01C7 => Step::Block,
        _ => Step::Leave,
    }
}

struct Ran {
    sent: Vec<u8>,
    end: Action,
}

impl Ran {
    fn blocks(&self) -> usize {
        self.sent.iter().filter(|o| **o == 0xC7).count()
    }
    fn failure(&self) -> (Reason, String) {
        match &self.end {
            Action::Failed(f) => (f.reason, f.step.clone()),
            other => panic!("not failed: {other:?}"),
        }
    }
}

/// Run the machine to its end against the fake radio. The first `drop_blocks` block answers are lost.
fn drive(
    m: &mut PreparedRead<Hooks>,
    checker: &Checker,
    radio: &mut FakeRadio,
    drop_blocks: usize,
) -> Ran {
    let mut dropped = 0;
    let (mut now, mut deadline) = (0u64, 0u64);
    let mut sent = Vec::new();
    let mut actions = m.start(now);
    for _ in 0..200 {
        let mut request = None;
        for a in actions {
            match a {
                Action::Send(f) => request = Some(f),
                Action::Wait(d) => deadline = d,
                Action::Done(_) | Action::Failed(_) => return Ran { sent, end: a },
                _ => {}
            }
        }
        let f = request.expect("the machine sends or ends");
        sent.push((opcode_of(&f) & 0xFF) as u8);
        checker.borrow_mut().expect(step_of(&f), &f);
        let mut transfers = radio.respond(&f);
        if opcode_of(&f) == 0x01C7 && dropped < drop_blocks {
            dropped += 1;
            transfers.clear();
        }
        if radio.disconnected {
            actions = m.disconnected();
            continue;
        }
        now += 1;
        let mut next = Vec::new();
        for t in transfers.iter().filter(|t| !t.is_empty()) {
            next.extend(m.feed(t, now));
        }
        if !next
            .iter()
            .any(|a| matches!(a, Action::Send(_) | Action::Done(_) | Action::Failed(_)))
        {
            now = deadline;
            next = m.tick(now);
        }
        actions = next;
    }
    panic!("the run does not end");
}

/// The leave frame that the kit's session core would send now, and what the radio answers to it.
fn leave_exchange(m: &PreparedRead<Hooks>, radio: &mut FakeRadio) -> Vec<Vec<u8>> {
    let leave = m.leave_frame().expect("the pack declares a leave frame");
    assert_eq!(leave.step, "leave");
    assert_eq!(leave.timeout_ms, 3000);
    assert_eq!(opcode_of(&leave.frame), 0x01C6);
    radio.respond(&leave.frame)
}

// REQ-16
#[test]
fn a_good_read_returns_the_stream_and_leaves_once() {
    let (mut m, c) = machine();
    let mut radio = FakeRadio::good();
    let ran = drive(&mut m, &c, &mut radio, 0);
    let Action::Done(Outcome::Image(image)) = &ran.end else {
        panic!("{:?}", ran.end)
    };
    assert_eq!(image.len(), STREAM_LENGTH as usize);
    assert_eq!(image[..], radio.stream[..]);
    assert_eq!(radio.leaves(), 1);
    assert_eq!(m.mode(), Mode::Left);
}

// REQ-8
#[test]
fn a_silent_step_is_a_timeout_that_names_its_step() {
    for (opcode, step) in [(0x01C5, "enter"), (0x01D3, "prepare"), (0x01C7, "block")] {
        let (mut m, c) = machine();
        let mut radio = FakeRadio::failing(opcode, Fail::Silent);
        let ran = drive(&mut m, &c, &mut radio, 0);
        assert_eq!(ran.failure(), (Reason::Timeout, step.to_string()));
    }
}

// REQ-8
#[test]
fn a_block_that_fails_twice_and_then_answers_is_read() {
    let (mut m, c) = machine();
    let mut radio = FakeRadio::good();
    let ran = drive(&mut m, &c, &mut radio, 2);
    assert!(
        matches!(ran.end, Action::Done(Outcome::Image(_))),
        "{:?}",
        ran.end
    );
    // the first block: two lost, one answered; the second block: one
    assert_eq!(ran.blocks(), 4);
}

// REQ-8
#[test]
fn a_block_that_fails_three_times_ends_after_exactly_three_attempts() {
    let (mut m, c) = machine();
    let mut radio = FakeRadio::good();
    let ran = drive(&mut m, &c, &mut radio, 3);
    assert_eq!(ran.failure(), (Reason::Timeout, "block".to_string()));
    assert_eq!(ran.blocks(), 3);
}

// REQ-8
#[test]
fn a_damaged_block_answer_is_repeated_at_most_twice() {
    let (mut m, c) = machine();
    let mut radio = FakeRadio::failing(0x01C7, Fail::OuterChecksum);
    let ran = drive(&mut m, &c, &mut radio, 0);
    assert_eq!(ran.failure(), (Reason::Checksum, "block".to_string()));
    assert_eq!(ran.blocks(), 3);
}

// REQ-8
#[test]
fn a_status_error_and_a_late_answer_are_not_repeated() {
    for mode in [Fail::Status(1), Fail::WrongOpcode, Fail::NotSupported] {
        let (mut m, c) = machine();
        let mut radio = FakeRadio::failing(0x01C7, mode);
        let ran = drive(&mut m, &c, &mut radio, 0);
        assert!(matches!(ran.end, Action::Failed(_)), "{mode:?}");
        assert_eq!(ran.blocks(), 1, "{mode:?}");
    }
}

// REQ-16
#[test]
fn after_a_failure_past_the_enter_the_machine_asks_for_one_leave() {
    let cases = [
        (0x01D3, Fail::Silent),
        (0x01D3, Fail::Status(1)),
        (0x01C7, Fail::Silent),
        (0x01C7, Fail::Status(1)),
        (0x01C7, Fail::InnerChecksum),
        (0x01C7, Fail::WrongNumber(9)),
    ];
    for (opcode, mode) in cases {
        let (mut m, c) = machine();
        let mut radio = FakeRadio::failing(opcode, mode);
        let ran = drive(&mut m, &c, &mut radio, 0);
        assert!(
            matches!(ran.end, Action::Failed(_)),
            "{opcode:#06x} {mode:?}"
        );
        assert_eq!(m.mode(), Mode::Entered, "{opcode:#06x} {mode:?}");
        let answers = leave_exchange(&m, &mut radio);
        assert_eq!(radio.leaves(), 1, "{opcode:#06x} {mode:?}");
        assert!(answers.iter().any(|a| m.accepts_leave_answer(a)));
    }
}

// REQ-16
#[test]
fn a_failed_or_lost_enter_asks_for_one_leave() {
    for mode in [Fail::LostEnter, Fail::Status(1), Fail::OuterChecksum] {
        let (mut m, c) = machine();
        let mut radio = FakeRadio::failing(0x01C5, mode);
        let ran = drive(&mut m, &c, &mut radio, 0);
        assert!(matches!(ran.end, Action::Failed(_)), "{mode:?}");
        assert_eq!(m.mode(), Mode::Entering, "{mode:?}");
        assert_eq!(radio.leaves(), 0, "{mode:?}");
        leave_exchange(&m, &mut radio);
        assert_eq!(radio.leaves(), 1, "{mode:?}");
    }
}

// REQ-16. A kit gap: after a failure the kit joins all bytes that follow the leave frame and gives them to the pack
// as one piece, so a late answer hides the good leave answer behind it.
#[test]
fn a_late_answer_after_a_failure_hides_the_good_leave_answer() {
    let (mut m, c) = machine();
    let mut radio = FakeRadio::failing(0x01C6, Fail::LateBeforeLeave);
    let ran = drive(&mut m, &c, &mut radio, 3);
    assert_eq!(ran.failure(), (Reason::Timeout, "block".to_string()));
    let answers = leave_exchange(&m, &mut radio);
    assert_eq!(answers.len(), 2);
    assert!(m.accepts_leave_answer(&answers[1]), "good on its own");
    let mut heard = Vec::new();
    for a in &answers {
        heard.extend(a);
        assert!(!m.accepts_leave_answer(&heard));
    }
    assert_eq!(radio.leaves(), 1);
}

// REQ-16. The same kit gap after a complete read: the first answer after the leave frame decides.
#[test]
fn a_late_answer_before_the_leave_answer_fails_a_complete_read() {
    let (mut m, c) = machine();
    let mut radio = FakeRadio::failing(0x01C6, Fail::LateBeforeLeave);
    let ran = drive(&mut m, &c, &mut radio, 0);
    assert_eq!(
        ran.failure(),
        (Reason::UnexpectedAnswer, "leave".to_string())
    );
    assert_eq!(radio.leaves(), 1);
}

// REQ-3. A kit gap: the kit's framing does not refuse bytes behind a frame. Only the pack's assembler does.
#[test]
fn the_kit_reads_on_when_extra_bytes_follow_an_answer() {
    for opcode in [0x01C5, 0x01D3, 0x01C7, 0x01C6] {
        let (mut m, c) = machine();
        let mut radio = FakeRadio::failing(opcode, Fail::ExtraBytes);
        let ran = drive(&mut m, &c, &mut radio, 0);
        let Action::Done(Outcome::Image(image)) = &ran.end else {
            panic!("{opcode:#06x}: {:?}", ran.end)
        };
        assert_eq!(image[..], radio.stream[..], "{opcode:#06x}");
    }
}

// REQ-16
#[test]
fn a_disconnect_ends_the_run_and_the_leave_attempt_gets_no_answer() {
    let (mut m, c) = machine();
    let mut radio = FakeRadio::failing(0x01C7, Fail::Disconnect);
    let ran = drive(&mut m, &c, &mut radio, 0);
    assert_eq!(ran.failure(), (Reason::Disconnected, "block".to_string()));
    assert_eq!(m.mode(), Mode::Entered);
    // one attempt: the radio is gone, so nothing comes back and nothing is recorded as received
    assert!(leave_exchange(&m, &mut radio).is_empty());
    assert_eq!(radio.leaves(), 0);
}
