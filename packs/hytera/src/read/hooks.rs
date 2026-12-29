//! The hooks of the kit's prepared read (capability `codeplug-read`): the frames of the connect, enter, prepare, block
//! and leave steps and the checks of their answers. The kit's machine runs the steps, the retry of a block and the
//! leave frame; the hooks only build frames and judge answers. The state of one hook object is that of one read: no
//! shared or global state.

use std::cell::{Cell, RefCell};

use rigpack_proto::{AnswerError as KitError, PreparedHooks};

use crate::proto::{
    block_request, connect_request, data_request, AnswerChecker, AnswerError, Step,
    STREAM_LENGTH_BOUND,
};

/// The offset of the image size in the prepare answer payload; the stream length sits at offset 2.
const IMAGE_SIZE_AT: usize = 6;
/// The offset of the unpacked size in the first bytes of the stream.
const STREAM_SIZE_AT: usize = 5;

/// The hooks of one read.
pub(crate) struct ReadHooks {
    checker: RefCell<AnswerChecker>,
    image_size: Cell<Option<u32>>,
}

impl ReadHooks {
    pub(crate) fn new() -> ReadHooks {
        ReadHooks {
            checker: RefCell::new(AnswerChecker::new()),
            image_size: Cell::new(None),
        }
    }

    fn judge(&self, step: Step, request: &[u8], frame: &[u8]) -> Result<Vec<u8>, AnswerError> {
        let mut checker = self.checker.borrow_mut();
        checker.expect(step, request);
        checker.check(frame)
    }
}

/// The kit's error of a refused answer: a damaged answer is a checksum error, a refusal of the radio is a Nak and any
/// other form error is unexpected. At the enter step a Nak is never returned: an answer that is not good leaves the
/// mode of the radio uncertain, so the kit must send the leave frame.
fn kit_error(error: &AnswerError, step: Step) -> KitError {
    match error.check() {
        "outer-checksum" | "inner-checksum" => KitError::Checksum,
        "status" | "not-supported" if step != Step::Enter => KitError::Nak,
        _ => KitError::Unexpected,
    }
}

fn le32(bytes: &[u8], at: usize) -> Option<u32> {
    let b = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

impl PreparedHooks for ReadHooks {
    fn prepare_frame(&self) -> Vec<u8> {
        let frame = data_request(0x01D3, &[0; 9]);
        self.checker.borrow_mut().expect(Step::Prepare, &frame);
        frame
    }

    fn prepare_answer(&self, frame: &[u8]) -> Result<Vec<u8>, KitError> {
        let payload = self
            .checker
            .borrow_mut()
            .check(frame)
            .map_err(|e| kit_error(&e, Step::Prepare))?;
        self.image_size.set(le32(&payload, IMAGE_SIZE_AT));
        Ok(payload)
    }

    fn block_frame(&self, address: u32, length: usize) -> Vec<u8> {
        let frame = block_request(address, u16::try_from(length).unwrap_or(u16::MAX));
        self.checker.borrow_mut().expect(Step::Block, &frame);
        frame
    }

    fn block_answer(
        &self,
        address: u32,
        _length: usize,
        frame: &[u8],
    ) -> Result<Vec<u8>, KitError> {
        let payload = self
            .checker
            .borrow_mut()
            .check(frame)
            .map_err(|e| kit_error(&e, Step::Block))?;
        let data = payload.get(13..).unwrap_or_default().to_vec();
        if address == 0 {
            // The size at offset 5 of the stream must be the image size that the prepare answer announced.
            match (le32(&data, STREAM_SIZE_AT), self.image_size.get()) {
                (Some(stream), Some(prepare)) if stream == prepare => {}
                _ => return Err(KitError::Unexpected),
            }
        }
        Ok(data)
    }

    fn connect_frame(&self) -> Option<Vec<u8>> {
        Some(connect_request())
    }

    fn connect_answer(&self, frame: &[u8]) -> Result<(), KitError> {
        self.judge(Step::Connect, &connect_request(), frame)
            .map(|_| ())
            .map_err(|e| kit_error(&e, Step::Connect))
    }

    fn size_bound(&self) -> Option<&'static str> {
        Some(STREAM_LENGTH_BOUND)
    }

    fn enter_frame(&self) -> Option<Vec<u8>> {
        Some(enter_request())
    }

    fn enter_answer(&self, frame: &[u8]) -> Result<(), KitError> {
        self.judge(Step::Enter, &enter_request(), frame)
            .map(|_| ())
            .map_err(|e| kit_error(&e, Step::Enter))
    }

    fn leave_frame(&self) -> Option<Vec<u8>> {
        Some(leave_request())
    }

    fn leave_answer(&self, frame: &[u8]) -> Result<(), KitError> {
        self.judge(Step::Leave, &leave_request(), frame)
            .map(|_| ())
            .map_err(|e| kit_error(&e, Step::Leave))
    }
}

/// The enter request: mode 0 and 16 zero bytes.
fn enter_request() -> Vec<u8> {
    data_request(0x01C5, &[0; 17])
}

/// The leave request: the byte 00.
fn leave_request() -> Vec<u8> {
    data_request(0x01C6, &[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::{block_request, gate_check, inner_checksum, STREAM_LENGTH_BOUND};

    /// An answer packet of the radio, with the checksums of the pack's own builders.
    fn answer(opcode: u16, payload: &[u8], number: u16) -> Vec<u8> {
        let op = opcode | 0x8000;
        let mut inner = vec![0x02];
        inner.extend(op.to_le_bytes());
        inner.extend((payload.len() as u16).to_le_bytes());
        inner.extend(payload);
        inner.push(inner_checksum(op, payload));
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

    // REQ-11
    #[test]
    fn the_size_bound_hook_names_the_session_bound_that_the_kit_narrows_to_the_announced_length() {
        let hooks = ReadHooks::new();
        let name = hooks.size_bound().expect("the hook names a session bound");
        assert_eq!(name, STREAM_LENGTH_BOUND);
        // the prepare answer announces a stream length of 3000 bytes
        let _ = hooks.prepare_frame();
        let mut payload = vec![0, 0];
        payload.extend(3000u32.to_le_bytes());
        payload.extend(4735u32.to_le_bytes());
        let accepted = hooks
            .prepare_answer(&answer(0x01D3, &payload, 1))
            .expect("the prepare answer is good");
        let announced = le32(&accepted, 2).expect("the answer holds the stream length");
        assert_eq!(announced, 3000);
        // the kit narrows the bound of that name to the announced length: the gate of that session
        assert!(gate_check(0x0A11, &block_request(1500, 1500), Some(announced)).is_ok());
        assert!(
            gate_check(0x0A11, &block_request(1500, 1501), Some(announced)).is_err(),
            "a block read that ends one byte after the announced length is refused"
        );
    }
}
