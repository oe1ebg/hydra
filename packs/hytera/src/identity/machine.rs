//! The identify machine: the frames of the identify run, in order, and the checks of their answers.
//!
//! The machine only turns events into actions. The kit's driver runs the session, the gate and the transport. Every
//! answer goes through the pack's [`Assembler`] and [`AnswerChecker`]. The first failure ends the run, with the step
//! in the failure. Nothing is retried. The values of the identity answers are private: the machine checks them and
//! drops them, except the model text.

use rigpack_proto::{Action, Failure, Identity, Machine, Outcome, Reason};

use super::printable_ascii;
use crate::proto::{connect_request, data_request, AnswerChecker, AnswerError, Assembler, Step};

/// The wait for each answer, in milliseconds. It is the `timeout_ms` of the declared identify steps (a test compares).
pub(crate) const STEP_TIMEOUT_MS: u64 = 3000;

/// The offset of the model text in the answer payload, and the end of the payload.
const TEXT_START: usize = 8;
const PAYLOAD_LEN: usize = 72;

/// One request of the run and the step it belongs to.
struct Request {
    step: Step,
    /// The index of a string query. A failure names it, because the three string queries have the same step name.
    index: Option<u8>,
    frame: Vec<u8>,
}

fn plan() -> Vec<Request> {
    let mut plan = vec![
        Request {
            step: Step::Connect,
            index: None,
            frame: connect_request(),
        },
        Request {
            step: Step::QueryBlock,
            index: None,
            frame: data_request(0x0205, &[0]),
        },
        Request {
            step: Step::QueryModel,
            index: None,
            frame: data_request(0x0203, &[0]),
        },
    ];
    for index in [0u8, 4, 9] {
        plan.push(Request {
            step: Step::QueryString,
            index: Some(index),
            frame: data_request(0x0201, &[index]),
        });
    }
    plan
}

/// The source kinds of the model text form. One radio has shown it, so the form stays unconfirmed.
#[cfg(test)]
pub(crate) const MODEL_TEXT_SOURCE_KINDS: [&str; 2] = ["generator", "radio"];
/// The status of the form of the model text.
#[cfg(test)]
pub(crate) const MODEL_TEXT_FORM_STATUS: &str = "unconfirmed";

/// The model text of a `query_model` answer payload: UTF-16LE from offset 8, up to the first zero code unit or the end
/// of the 72 bytes. `None` for a payload that has the wrong size, a text that does not decode, an empty text or a text
/// that is not printable ASCII. The form is the synthetic generator's, not confirmed on a radio: with another form, the
/// text could hold private bytes as other characters.
pub(crate) fn model_text(payload: &[u8]) -> Option<String> {
    if payload.len() != PAYLOAD_LEN {
        return None;
    }
    let units = payload[TEXT_START..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0);
    let text: String = char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .ok()?;
    if text.is_empty() || !printable_ascii(&text) {
        return None;
    }
    Some(text)
}

/// The reason of the kit for a refused answer. A status error and a not-supported answer are a refusal of the radio;
/// a damaged answer is a checksum error; any other form error is an unexpected answer.
fn reason_of(error: &AnswerError) -> Reason {
    match error.check() {
        "outer-checksum" | "inner-checksum" => Reason::Checksum,
        "status" | "not-supported" => Reason::Nak,
        _ => Reason::UnexpectedAnswer,
    }
}

/// The identify machine. It holds no answer value except the model text.
pub(crate) struct IdentifyMachine {
    plan: Vec<Request>,
    at: usize,
    checker: AnswerChecker,
    assembler: Assembler,
    buffered: bool,
    deadline: u64,
    started: bool,
    done: bool,
    model: Option<String>,
}

impl IdentifyMachine {
    pub(crate) fn new() -> IdentifyMachine {
        IdentifyMachine {
            plan: plan(),
            at: 0,
            checker: AnswerChecker::new(),
            assembler: Assembler::new(),
            buffered: false,
            deadline: 0,
            started: false,
            done: false,
            model: None,
        }
    }

    fn active(&self) -> bool {
        self.started && !self.done
    }

    fn step(&self) -> Step {
        self.plan[self.at].step
    }

    fn next_request(&mut self, now: u64) -> Vec<Action> {
        let request = &self.plan[self.at];
        self.checker.expect(request.step, &request.frame);
        self.assembler = Assembler::for_step(request.step);
        self.buffered = false;
        self.deadline = now.saturating_add(STEP_TIMEOUT_MS);
        vec![
            Action::Send(request.frame.clone()),
            Action::Wait(self.deadline),
        ]
    }

    fn fail(&mut self, reason: Reason) -> Vec<Action> {
        self.done = true;
        vec![Action::Failed(Failure {
            reason,
            step: self.step().name().to_string(),
            address: None,
            key: self.plan[self.at].index.map(|i| format!("index {i:02}")),
        })]
    }

    fn answered(&mut self, payload: &[u8], now: u64) -> Vec<Action> {
        if self.step() == Step::QueryModel {
            match model_text(payload) {
                Some(text) => self.model = Some(text),
                None => return self.fail(Reason::UnexpectedAnswer),
            }
        }
        if self.at + 1 < self.plan.len() {
            self.at += 1;
            return self.next_request(now);
        }
        self.done = true;
        match self.model.take() {
            Some(model) => vec![Action::Done(Outcome::Identity(Identity {
                model,
                firmware: String::new(),
                size: 0,
            }))],
            None => vec![Action::Failed(Failure {
                reason: Reason::UnexpectedAnswer,
                step: Step::QueryModel.name().to_string(),
                address: None,
                key: None,
            })],
        }
    }
}

impl Machine for IdentifyMachine {
    fn start(&mut self, now: u64) -> Vec<Action> {
        if self.started || self.done {
            return Vec::new();
        }
        self.started = true;
        self.next_request(now)
    }

    fn feed(&mut self, bytes: &[u8], now: u64) -> Vec<Action> {
        if !self.active() || bytes.is_empty() {
            return Vec::new();
        }
        match self.assembler.push(bytes) {
            Err(error) => self.fail(reason_of(&error)),
            Ok(None) => {
                self.buffered = true;
                vec![Action::Wait(self.deadline)]
            }
            Ok(Some(frame)) => match self.checker.check(&frame) {
                Err(error) => self.fail(reason_of(&error)),
                Ok(payload) => self.answered(&payload, now),
            },
        }
    }

    fn tick(&mut self, now: u64) -> Vec<Action> {
        if !self.active() {
            return Vec::new();
        }
        if now >= self.deadline {
            let reason = if self.buffered {
                Reason::ShortAnswer
            } else {
                Reason::Timeout
            };
            return self.fail(reason);
        }
        vec![Action::Wait(self.deadline)]
    }

    fn disconnected(&mut self) -> Vec<Action> {
        if !self.active() {
            return Vec::new();
        }
        self.fail(Reason::Disconnected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload_with(text: &[u16]) -> Vec<u8> {
        let mut p = vec![0u8; PAYLOAD_LEN];
        for (i, unit) in text.iter().enumerate() {
            let at = TEXT_START + 2 * i;
            p[at..at + 2].copy_from_slice(&unit.to_le_bytes());
        }
        p
    }

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn the_model_text_form_has_two_source_kinds_and_stays_unconfirmed() {
        assert_eq!(MODEL_TEXT_SOURCE_KINDS, ["generator", "radio"]);
        assert_eq!(MODEL_TEXT_FORM_STATUS, "unconfirmed");
    }

    #[test]
    fn a_good_text_is_returned_exactly() {
        let p = payload_with(&units("XY-1 test"));
        assert_eq!(model_text(&p).as_deref(), Some("XY-1 test"));
    }

    #[test]
    fn the_text_ends_at_the_first_zero_unit() {
        let mut u = units("AB");
        u.push(0);
        u.extend(units("CD"));
        assert_eq!(model_text(&payload_with(&u)).as_deref(), Some("AB"));
    }

    #[test]
    fn a_text_that_fills_the_payload_is_read_to_its_end() {
        let u = vec![0x41u16; 32];
        assert_eq!(model_text(&payload_with(&u)).map(|t| t.len()), Some(32));
    }

    #[test]
    fn a_bad_text_gives_none() {
        assert_eq!(model_text(&payload_with(&[])), None);
        assert_eq!(model_text(&payload_with(&[0x41, 0xD800, 0x42])), None);
        assert_eq!(model_text(&payload_with(&[0x41, 0x0007, 0x42])), None);
        assert_eq!(model_text(&payload_with(&[0x41, 0x007F])), None);
        assert_eq!(model_text(&payload_with(&[0x41, 0x00E4])), None);
        assert_eq!(model_text(&payload_with(&[0x41, 0x202E])), None);
        // an ASCII text in the place of the UTF-16LE text
        let mut p = vec![0u8; PAYLOAD_LEN];
        p[TEXT_START..TEXT_START + 6].copy_from_slice(b"SYN-10");
        assert_eq!(model_text(&p), None);
        assert_eq!(model_text(&[0; 10]), None);
    }

    #[test]
    fn the_timeout_is_the_declared_one() {
        let value = crate::spec().dictionary("protocol.json").unwrap();
        for step in value["steps"].as_array().unwrap() {
            let key = step["key"].as_str().unwrap();
            if ["connect", "query_block", "query_model", "query_string"].contains(&key) {
                assert_eq!(step["timeout_ms"], STEP_TIMEOUT_MS, "{key}");
            }
        }
    }

    /// An answer packet of the radio, with the checksums of the pack's own builders.
    fn answer(opcode: u16, payload: &[u8], number: u16) -> Vec<u8> {
        let op = opcode | 0x8000;
        let mut inner = vec![0x02];
        inner.extend(op.to_le_bytes());
        inner.extend((payload.len() as u16).to_le_bytes());
        inner.extend(payload);
        inner.push(crate::proto::inner_checksum(op, payload));
        inner.push(0x03);
        let mut p = vec![0x7E, 4, 0, 0, 0x10, 0x20];
        p.extend(number.to_be_bytes());
        p.extend(((12 + inner.len()) as u16).to_be_bytes());
        p.extend([0, 0]);
        p.extend(inner);
        let sum = crate::proto::outer_checksum(&p);
        p[10..12].copy_from_slice(&sum.to_le_bytes());
        p
    }

    fn connect_answer() -> Vec<u8> {
        let mut p = vec![0x7E, 4, 0, 0xFD, 0x10, 0x20, 0, 0, 0, 12, 0, 0];
        let sum = crate::proto::outer_checksum(&p);
        p[10..12].copy_from_slice(&sum.to_le_bytes());
        p
    }

    /// The answers of a good radio, in the order of the run.
    fn good_answers() -> Vec<Vec<u8>> {
        let model = payload_with(&units("SYN-1"));
        let mut answers = vec![connect_answer()];
        answers.push(answer(0x0205, &[0; 40], 1));
        answers.push(answer(0x0203, &model, 2));
        for (n, index) in [0u8, 4, 9].into_iter().enumerate() {
            let mut p = vec![0u8; 72];
            p[4] = index;
            answers.push(answer(0x0201, &p, 3 + n as u16));
        }
        answers
    }

    #[test]
    fn a_failure_at_a_string_query_names_its_index() {
        let expected = [
            ("connect", None),
            ("query_block", None),
            ("query_model", None),
            ("query_string", Some("index 00")),
            ("query_string", Some("index 04")),
            ("query_string", Some("index 09")),
        ];
        for (n, (step, key)) in expected.into_iter().enumerate() {
            let mut m = IdentifyMachine::new();
            m.start(0);
            for frame in &good_answers()[..n] {
                m.feed(frame, 0);
            }
            let failed = m.tick(STEP_TIMEOUT_MS);
            assert!(
                matches!(&failed[0], Action::Failed(f) if f.step == step && f.key.as_deref() == key),
                "{failed:?}"
            );
        }
    }

    #[test]
    fn a_good_run_gives_an_identity_of_size_0_with_an_empty_firmware() {
        let mut m = IdentifyMachine::new();
        let mut actions = m.start(0);
        for frame in good_answers() {
            assert!(matches!(actions[0], Action::Send(_)), "{actions:?}");
            actions = m.feed(&frame, 1);
        }
        assert_eq!(
            actions,
            vec![Action::Done(Outcome::Identity(Identity {
                model: "SYN-1".to_string(),
                firmware: String::new(),
                size: 0,
            }))]
        );
        assert!(m.feed(&[1, 2, 3], 2).is_empty());
    }

    #[test]
    fn a_silent_radio_times_out_and_a_cut_answer_is_short() {
        let mut m = IdentifyMachine::new();
        m.start(0);
        assert!(matches!(m.tick(10)[0], Action::Wait(_)));
        let failed = m.tick(STEP_TIMEOUT_MS);
        assert!(matches!(&failed[0], Action::Failed(f)
            if f.reason == Reason::Timeout && f.step == "connect"));

        let mut m = IdentifyMachine::new();
        m.start(0);
        let answer = connect_answer();
        m.feed(&answer[..6], 1);
        let failed = m.tick(STEP_TIMEOUT_MS);
        assert!(matches!(&failed[0], Action::Failed(f) if f.reason == Reason::ShortAnswer));
    }
}
