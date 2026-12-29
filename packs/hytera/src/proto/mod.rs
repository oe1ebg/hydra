//! The frame layers and the read gate of the read path (capabilities `frame-protocol` and `read-gate`).
//!
//! The module builds the requests of the read path, assembles answers from IN transfers by the outer length, and
//! checks every answer in the order outer, inner, opcode, status, exact length. It asks the kit's gate about every
//! frame, with the pack's declaration and one pack refinement that checks both checksums. These parts work on byte
//! buffers only. `driver` starts the kit's driver for the identify run (capability `radio-identity`) and for the
//! prepared-announced read (capability `codeplug-read`): the kit opens the device, sends the frames and runs the
//! session, so the module has no session loop, no retry and no leave code. No error holds payload bytes.

mod answer;
mod driver;
mod frame;
mod gate;

pub use answer::{AnswerChecker, AnswerError, Assembler};
pub(crate) use driver::{run_identify_with, run_read};
pub use frame::{
    block_request, connect_request, data_request, inner_checksum, outer_checksum, BLOCK_SELECTOR,
    MAX_BLOCK_LENGTH,
};
pub use gate::{allowlist_entry_count, gate_check, Refusal, STREAM_LENGTH_BOUND};

/// The size of one IN read. It holds the largest answer ([`MAX_FRAME`]) with room.
pub const IN_BUFFER_SIZE: usize = 4096;

/// The smallest outer packet: the header alone (the connect request and its answer).
pub const MIN_FRAME: usize = 12;

/// The largest outer packet: a block answer of 1500 data bytes (12 + 7 + 13 + 1500).
pub const MAX_FRAME: usize = 1532;

/// The hint of the error when the enter answer is bad. The kit then sends one leave frame, but the pack does not know
/// the radio's mode, so the radio may still be in its read mode. A lost enter answer ends with the kit's timeout error, which the pack cannot extend: it
/// has no hint. The kit's hook error carries no text, so this hint reaches the user only when the code of the live
/// read shows the pack's own error (both are kit gaps, `read-gate` H4.7).
pub const LOST_ENTER_HINT: &str =
    "the radio may still be in its read mode: switch the radio off and on before the next session";

/// A step of the read path. Errors name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The connect request and the connect-accepted answer.
    Connect,
    /// The identity block query (0x0205).
    QueryBlock,
    /// The model string query (0x0203).
    QueryModel,
    /// The string query by index (0x0201).
    QueryString,
    /// Enter the read mode (0x01C5).
    Enter,
    /// Prepare the read (0x01D3).
    Prepare,
    /// One block read (0x01C7).
    Block,
    /// Leave the read mode (0x01C6).
    Leave,
}

impl Step {
    /// The name of the step, as the declaration and the errors use it.
    pub fn name(self) -> &'static str {
        match self {
            Step::Connect => "connect",
            Step::QueryBlock => "query_block",
            Step::QueryModel => "query_model",
            Step::QueryString => "query_string",
            Step::Enter => "enter",
            Step::Prepare => "prepare",
            Step::Block => "block",
            Step::Leave => "leave",
        }
    }
}

impl std::fmt::Display for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}
