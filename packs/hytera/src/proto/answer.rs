//! Answer assembly and the answer checks. An answer is accepted only when every check passes, in the order outer,
//! inner, opcode, status, exact length. Nothing is repaired or guessed, and no error holds payload bytes.

use std::fmt;

use super::frame::{
    outer_checksum, CONNECT_ACCEPTED, DATA, HOST, INNER_END, INNER_TYPE, RADIO, START,
    VERSION_ANSWER,
};
use super::{Step, MAX_FRAME, MIN_FRAME};

/// The answer opcode of "not supported".
const NOT_SUPPORTED: u16 = 0xF001;
/// The inner opcode of the leave request.
const LEAVE: u16 = 0x01C6;
/// The largest stream length of a prepare answer (16 MiB).
const MAX_STREAM: u32 = 16 << 20;
/// The largest image size of a prepare answer (64 MiB).
const MAX_IMAGE: u32 = 64 << 20;

/// Why an answer was refused. It names the step (when known) and the failed check, and holds no payload byte.
#[derive(Clone, PartialEq, Eq)]
pub struct AnswerError {
    step: Option<Step>,
    check: &'static str,
    status: Option<u8>,
    detail: &'static str,
}

impl AnswerError {
    fn new(step: Option<Step>, check: &'static str, detail: &'static str) -> AnswerError {
        AnswerError {
            step,
            check,
            status: None,
            detail,
        }
    }

    /// The name of the failed check, for example `outer-checksum` or `status`.
    pub fn check(&self) -> &'static str {
        self.check
    }

    /// The step whose answer failed, when it is known.
    pub fn step(&self) -> Option<Step> {
        self.step
    }

    /// The status byte of a status error.
    pub fn status(&self) -> Option<u8> {
        self.status
    }

    /// True when a repeat of the same request may help: only a damaged answer (a checksum). A status error, a
    /// not-supported answer, a password and every form error are never retried.
    pub fn may_retry(&self) -> bool {
        matches!(self.check, "outer-checksum" | "inner-checksum")
    }
}

impl fmt::Display for AnswerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.step {
            Some(step) => write!(f, "the {step} answer fails the check {}", self.check)?,
            None => write!(f, "an answer fails the check {}", self.check)?,
        }
        if let Some(s) = self.status {
            write!(f, " (status {s})")?;
        }
        write!(f, ": {}", self.detail)?;
        // After a bad enter answer the kit sends one leave frame, but the radio's mode is not known. The hint therefore
        // asks the user to switch the radio off and on. A password error is a clear refusal and gets no hint.
        if self.step == Some(Step::Enter) && self.check != "password" {
            write!(f, "; {}", super::LOST_ENTER_HINT)?;
        }
        Ok(())
    }
}

impl fmt::Debug for AnswerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnswerError")
            .field("step", &self.step.map(Step::name))
            .field("check", &self.check)
            .field("status", &self.status)
            .field("detail", &self.detail)
            .finish()
    }
}

impl std::error::Error for AnswerError {}

/// Assembles one answer from IN transfers by the outer length. A transfer of 0 bytes is skipped. A length outside
/// 12 to 1532 is refused at the header, and bytes behind the frame are an error and are dropped.
///
/// An assembler that knows the step of the pending request names it in its errors, so that a bad enter answer gets
/// the hint to switch the radio off and on. A lost enter answer never reaches the assembler: it ends with the kit's
/// timeout error, without the hint.
///
/// The kit's session assembles by its own framing and does not use this type: it does not refuse extra bytes (a kit
/// gap, `read-gate` H4.7).
#[derive(Default)]
pub struct Assembler {
    buffer: Vec<u8>,
    step: Option<Step>,
}

/// Lengths only: the buffer can hold the serial number or the codeplug.
impl fmt::Debug for Assembler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Assembler")
            .field("buffered", &self.buffer.len())
            .field("step", &self.step)
            .finish()
    }
}

impl Assembler {
    /// An empty assembler with no step.
    pub fn new() -> Assembler {
        Assembler::default()
    }

    /// An empty assembler for the answer of `step`.
    pub fn for_step(step: Step) -> Assembler {
        Assembler {
            buffer: Vec::new(),
            step: Some(step),
        }
    }

    /// The step whose answer is assembled, when it is known.
    pub fn step(&self) -> Option<Step> {
        self.step
    }

    /// Add one IN transfer. `Ok(Some(frame))` when the frame is complete, `Ok(None)` while bytes are missing.
    pub fn push(&mut self, transfer: &[u8]) -> Result<Option<Vec<u8>>, AnswerError> {
        if transfer.is_empty() {
            return Ok(None);
        }
        self.buffer.extend_from_slice(transfer);
        if self.buffer.len() < 10 {
            return Ok(None);
        }
        let length = usize::from(u16::from_be_bytes([self.buffer[8], self.buffer[9]]));
        if !(MIN_FRAME..=MAX_FRAME).contains(&length) {
            self.buffer.clear();
            return Err(AnswerError::new(
                self.step,
                "outer-length",
                "the outer length is outside 12 to 1532",
            ));
        }
        if self.buffer.len() > length {
            self.buffer.clear();
            return Err(AnswerError::new(
                self.step,
                "extra-bytes",
                "bytes follow the end of the frame",
            ));
        }
        if self.buffer.len() == length {
            return Ok(Some(std::mem::take(&mut self.buffer)));
        }
        Ok(None)
    }
}

/// The request an answer is expected for.
#[derive(Clone, Copy, Debug)]
struct Pending {
    step: Step,
    /// The inner opcode of a data request; `None` for the connect request or a request that does not parse.
    opcode: Option<u16>,
    /// The address and length of a block read.
    block: Option<(u32, u16)>,
    /// The index of a string query.
    index: Option<u8>,
    connect: bool,
}

/// Checks the answers of one link: the form of each answer, against the pending request, and the packet numbers.
///
/// With L the last accepted number (0 after a connect) and S the data requests sent since, an answer is accepted
/// only if L < N <= L+S. A wrap past 0xFFFF is refused.
#[derive(Debug, Default)]
pub struct AnswerChecker {
    last: u16,
    sent: u32,
    pending: Option<Pending>,
}

impl AnswerChecker {
    /// A checker for a new link: the last number is 0 and no request is pending.
    pub fn new() -> AnswerChecker {
        AnswerChecker::default()
    }

    /// A checker whose last accepted number is `last`.
    pub fn with_last_number(last: u16) -> AnswerChecker {
        AnswerChecker {
            last,
            ..AnswerChecker::default()
        }
    }

    /// Note that `request` of `step` was sent. A data request counts one more toward the number window; a connect
    /// request starts the count again.
    pub fn expect(&mut self, step: Step, request: &[u8]) {
        let connect = request.len() == MIN_FRAME && request.get(3) == Some(&0xFE);
        if connect {
            self.last = 0;
            self.sent = 0;
            self.pending = Some(Pending {
                step,
                opcode: None,
                block: None,
                index: None,
                connect: true,
            });
            return;
        }
        self.sent = self.sent.saturating_add(1);
        let opcode = request
            .get(13..15)
            .map(|b| u16::from_le_bytes([b[0], b[1]]));
        let block = match (request.get(23..27), request.get(27..29)) {
            (Some(a), Some(l)) if opcode == Some(0x01C7) => Some((
                u32::from_le_bytes([a[0], a[1], a[2], a[3]]),
                u16::from_le_bytes([l[0], l[1]]),
            )),
            _ => None,
        };
        self.pending = Some(Pending {
            step,
            opcode,
            block,
            index: request.get(17).copied().filter(|_| opcode == Some(0x0201)),
            connect: false,
        });
    }

    /// Check one complete answer. `Ok(payload)` gives the payload of a data answer (empty for the connect answer).
    /// On an error the request stays pending; nothing of the answer is kept.
    pub fn check(&mut self, frame: &[u8]) -> Result<Vec<u8>, AnswerError> {
        let Some(p) = self.pending else {
            return Err(AnswerError::new(
                None,
                "unrequested",
                "a frame arrived with no request pending",
            ));
        };
        let step = Some(p.step);
        let err = |check, detail| AnswerError::new(step, check, detail);
        outer_checks(frame, p.connect).map_err(|(c, d)| err(c, d))?;
        if p.connect {
            if frame.len() != MIN_FRAME {
                return Err(err("length", "the connect answer is not 12 bytes"));
            }
            self.pending = None;
            return Ok(Vec::new());
        }
        // The number of the leave answer is not checked, and it does not move the last number.
        let leave = p.opcode == Some(LEAVE);
        let number = u16::from_be_bytes([frame[6], frame[7]]);
        if !leave {
            self.number(number).map_err(|(c, d)| err(c, d))?;
        }
        let inner = &frame[MIN_FRAME..];
        let (opcode, payload) = inner_checks(inner).map_err(|(c, d)| err(c, d))?;
        let Some(want) = p.opcode else {
            return Err(err("opcode", "the pending request has no opcode"));
        };
        if opcode == NOT_SUPPORTED && payload.is_empty() {
            return Err(err(
                "not-supported",
                "the radio does not support the request",
            ));
        }
        if opcode != want | 0x8000 {
            return Err(err(
                "opcode",
                "the answer opcode is not that of the request",
            ));
        }
        form_checks(p, payload).map_err(|e| AnswerError { step, ..e })?;
        if !leave {
            self.last = number;
            self.sent = 0;
        }
        self.pending = None;
        Ok(payload.to_vec())
    }

    fn number(&self, n: u16) -> Result<(), (&'static str, &'static str)> {
        let (last, top) = (u32::from(self.last), u32::from(self.last) + self.sent);
        let n = u32::from(n);
        if n <= last {
            if top > 0xFFFF && n <= top - 0x1_0000 {
                return Err(("number-wrap", "the packet number would wrap past 0xFFFF"));
            }
            return Err(("number-repeated", "a repeated or earlier answer"));
        }
        if n > top {
            return Err(("number", "the packet number is above the requests sent"));
        }
        Ok(())
    }
}

type Failed = (&'static str, &'static str);

fn outer_checks(frame: &[u8], connect: bool) -> Result<(), Failed> {
    if frame.len() < MIN_FRAME {
        return Err((
            "outer-length",
            "the answer is shorter than the outer header",
        ));
    }
    let checks: [(bool, Failed); 5] = [
        (
            frame[0] == START,
            ("outer-start", "the start byte is wrong"),
        ),
        (
            frame[1] == VERSION_ANSWER,
            ("outer-version", "the version is wrong"),
        ),
        (frame[2] == 0, ("outer-block", "the block byte is wrong")),
        (frame[4] == RADIO, ("outer-source", "the source is wrong")),
        (
            frame[5] == HOST,
            ("outer-destination", "the destination is wrong"),
        ),
    ];
    if let Some((_, failed)) = checks.into_iter().find(|(ok, _)| !ok) {
        return Err(failed);
    }
    let declared = usize::from(u16::from_be_bytes([frame[8], frame[9]]));
    if declared != frame.len() || !(MIN_FRAME..=MAX_FRAME).contains(&declared) {
        return Err(("outer-length", "the outer length does not fit the answer"));
    }
    if u16::from_le_bytes([frame[10], frame[11]]) != outer_checksum(frame) {
        return Err(("outer-checksum", "the outer checksum is wrong"));
    }
    match frame[3] {
        0x10 | 0xFC | 0xFB | 0xFA => Err((
            "outer-opcode",
            "the radio answered with an outer error opcode",
        )),
        CONNECT_ACCEPTED if connect => Ok(()),
        DATA if !connect => Ok(()),
        _ => Err(("outer-opcode", "the outer opcode does not fit the request")),
    }
}

fn inner_checks(inner: &[u8]) -> Result<(u16, &[u8]), Failed> {
    match inner.first() {
        None => return Err(("inner-length", "the answer has no inner frame")),
        Some(&t) if t != INNER_TYPE => return Err(("inner-type", "the inner type is wrong")),
        Some(_) => {}
    }
    if inner.len() < 7 {
        return Err(("inner-length", "the inner frame is too short"));
    }
    let n = usize::from(u16::from_le_bytes([inner[3], inner[4]]));
    if n + 7 != inner.len() {
        return Err(("inner-length", "the inner length does not fit the answer"));
    }
    let opcode = u16::from_le_bytes([inner[1], inner[2]]);
    let payload = &inner[5..5 + n];
    if inner[5 + n] != super::inner_checksum(opcode, payload) {
        return Err(("inner-checksum", "the inner checksum is wrong"));
    }
    if inner[6 + n] != INNER_END {
        return Err(("inner-end", "the inner end byte is wrong"));
    }
    Ok((opcode, payload))
}

fn status_error(status: u8, step: Step) -> AnswerError {
    let (check, detail) = if step == Step::Enter && matches!(status, 2 | 3) {
        ("password", "the radio is protected by a password")
    } else {
        ("status", "the radio refused the request")
    };
    AnswerError {
        step: Some(step),
        check,
        status: Some(status),
        detail,
    }
}

fn length(detail: &'static str) -> AnswerError {
    AnswerError::new(None, "length", detail)
}

/// The status and the exact form of a data answer, for the pending request.
fn form_checks(p: Pending, payload: &[u8]) -> Result<(), AnswerError> {
    let le16 = |i: usize| u16::from_le_bytes([payload[i], payload[i + 1]]);
    let le32 =
        |i: usize| u32::from_le_bytes([payload[i], payload[i + 1], payload[i + 2], payload[i + 3]]);
    let status = payload.first().copied();
    match p.opcode.unwrap_or_default() {
        LEAVE => {
            if let Some(s) = status.filter(|s| *s != 0) {
                return Err(status_error(s, p.step));
            }
            if payload != [0] {
                return Err(length("the leave answer is not the byte 00"));
            }
        }
        op @ (0x0205 | 0x0203 | 0x0201) => {
            if let Some(s) = status.filter(|s| *s != 0) {
                return Err(status_error(s, p.step));
            }
            let good = if op == 0x0205 { 40 } else { 72 };
            if payload.len() != good {
                return Err(length("the identity answer has a wrong size"));
            }
            if op == 0x0205 && payload[..8].iter().any(|b| *b != 0) {
                return Err(length(
                    "the identity block does not start with eight zero bytes",
                ));
            }
            // A late answer to another index has the same opcode and size, and its number can be in the window.
            if op == 0x0201 && p.index.map(u32::from) != Some(le32(4)) {
                return Err(AnswerError::new(
                    None,
                    "index",
                    "the string answer does not repeat the index of the request",
                ));
            }
        }
        0x01C5 => {
            let s = status.ok_or_else(|| length("the enter answer is empty"))?;
            if s != 0 {
                return Err(status_error(s, p.step));
            }
            if payload.len() < 4 || payload[1] != 0 {
                return Err(length("the enter answer has a wrong form"));
            }
            if usize::from(le16(2)) + 4 != payload.len() {
                return Err(length(
                    "the enter answer length disagrees with the inner length",
                ));
            }
        }
        0x01D3 => {
            let s = status.ok_or_else(|| length("the prepare answer is empty"))?;
            if s != 0 {
                return Err(status_error(s, p.step));
            }
            if payload.len() != 10 || payload[1] != 0 {
                return Err(length("the prepare answer has a wrong form"));
            }
            let (stream, image) = (le32(2), le32(6));
            if stream == 0 || stream > MAX_STREAM || image == 0 || image > MAX_IMAGE {
                return Err(AnswerError::new(
                    None,
                    "bounds",
                    "the stream length or the image size of the prepare answer is out of bounds",
                ));
            }
        }
        0x01C7 => {
            let s = status.ok_or_else(|| length("the block answer is empty"))?;
            if s != 0 {
                return Err(status_error(s, p.step));
            }
            let Some((address, count)) = p.block else {
                return Err(length("the pending block request has no address"));
            };
            if payload.len() != 13 + usize::from(count) {
                return Err(length("the block answer has a wrong size"));
            }
            if payload[1..7] != super::BLOCK_SELECTOR || le32(7) != address || le16(11) != count {
                return Err(length("the block answer does not echo the request"));
            }
        }
        _ => return Err(length("no answer form is known for the request")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic outer header whose length field is `length`.
    fn header(length: u16) -> Vec<u8> {
        let mut h = vec![START, VERSION_ANSWER, 0, DATA, RADIO, HOST, 0, 1];
        h.extend_from_slice(&length.to_be_bytes());
        h
    }

    #[test]
    fn assembler_errors_of_the_enter_step_carry_the_hint() {
        let err = Assembler::for_step(Step::Enter)
            .push(&header(4))
            .unwrap_err();
        assert_eq!(err.check(), "outer-length");
        assert_eq!(err.step(), Some(Step::Enter));
        assert!(err.to_string().contains(super::super::LOST_ENTER_HINT));

        let mut a = Assembler::for_step(Step::Enter);
        let mut bytes = header(12);
        bytes.extend_from_slice(&[0, 0, 0xAA]);
        let err = a.push(&bytes).unwrap_err();
        assert_eq!(err.check(), "extra-bytes");
        assert!(err.to_string().contains(super::super::LOST_ENTER_HINT));
    }

    #[test]
    fn assembler_errors_of_other_steps_have_no_hint() {
        let err = Assembler::new().push(&header(4)).unwrap_err();
        assert_eq!(err.step(), None);
        assert!(!err.to_string().contains(super::super::LOST_ENTER_HINT));
        let err = Assembler::for_step(Step::Leave)
            .push(&header(4))
            .unwrap_err();
        assert_eq!(err.step(), Some(Step::Leave));
        assert!(!err.to_string().contains(super::super::LOST_ENTER_HINT));
    }
}
