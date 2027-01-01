//! The read gate: the kit's gate with the pack's declaration (`spec/protocol.json`) and one refinement.
//!
//! The rules come only from the compiled-in declaration. The allowlist entries pin the whole envelope; the
//! refinement checks both checksums, which the pinned kit has no checksum kind for (oe1ebg/rigpack#473), and can
//! only narrow an entry. The deny entries are a second barrier; each has a reason here. The product id selects the
//! entries through their `targets`, and the stream length of the prepare answer is the session bound of the block
//! read. No function here changes a rule.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, OnceLock};

use rigpack_proto::gate::{FrameView, Gate, GatePack, GatePath, Refinement, Session};
use rigpack_proto::write_policy::Resolver;

use super::frame::envelope_holds;

/// The name of the session bound of the block read: the stream length of the prepare answer.
pub const STREAM_LENGTH_BOUND: &str = "stream_length";

/// The refinement every allowlist entry names: both checksums and the sizes of the envelope hold.
const ENVELOPE_CHECKSUMS: &str = "envelope_checksums";

/// The pack type of the gate. Only the module `proto` sees it: the gate here and the kit's driver of the identify run
/// (`driver`) use it. Nothing outside `proto` builds a gate of the pack.
pub(super) struct HyteraGate;

impl GatePack for HyteraGate {
    const ID: &'static str = "hydra.hytera";
    const PROTOCOL: &'static str = include_str!("../../spec/protocol.json");
    const REFINEMENTS: &'static [Refinement] = &[Refinement {
        name: ENVELOPE_CHECKSUMS,
        accepts: envelope_checksums,
    }];
    const RESOLVERS: &'static [Resolver] = &[];
}

fn envelope_checksums(view: &FrameView<'_>) -> bool {
    envelope_holds(view.bytes())
}

/// The reason of each deny entry of the declaration, by entry id.
const DENY_REASONS: &[(&str, &str)] = &[
    (
        "deny_outer_opcode",
        "an outer opcode other than connect and data",
    ),
    (
        "deny_inner_type",
        "an inner type other than 0x02 can make the radio transmit",
    ),
    (
        "deny_answer_opcode",
        "an inner opcode of 0x8000 and above is an answer, never a request",
    ),
    ("deny_no_start", "bytes without the start byte"),
    (
        "deny_enter_mode_1",
        "enter mode 1 reads with a password; a wrong one can count against a lock",
    ),
    ("deny_enter_mode_2", "enter modes 2 and 3 write"),
    ("deny_enter_mode_4", "enter mode 4 writes the flash"),
    ("deny_enter_mode_5", "enter mode 5 reads the reset log"),
    ("deny_enter_mode_6", "enter mode 6 is unknown"),
    ("deny_enter_mode_7", "enter mode 7 resets to the default"),
    ("deny_enter_mode_8", "enter modes 8 and 9 write"),
    ("deny_enter_mode_10", "enter modes 10 and 11 write a clone"),
    ("deny_enter_mode_12", "enter mode 12 shows unmasked secrets"),
    ("deny_enter_mode_13", "enter mode 13 is the offline log"),
    ("deny_enter_mode_14", "enter mode 14 updates the firmware"),
    ("deny_enter_mode_15", "enter mode 15 opens other memory"),
    ("deny_enter_mode_16", "enter modes 16 to 255 are unknown"),
    (
        "deny_enter_password",
        "enter mode 0 with a password byte that is not 0",
    ),
    (
        "deny_prepare_form",
        "a prepare frame with a byte that is not 0",
    ),
    ("deny_block_selector", "a block read with another selector"),
    ("deny_block_short", "a block read with a 10-byte payload"),
    ("deny_write", "writes the radio"),
    ("deny_flash", "programs or erases the flash"),
    ("deny_mode", "changes the mode or the session"),
    ("deny_settings", "changes the settings"),
    ("deny_clock", "sets the clock"),
    ("deny_host_data", "sends host data to the radio"),
    ("deny_licence", "changes a licence"),
    ("deny_reset", "resets the radio"),
    ("deny_loader", "drives the firmware loader"),
    ("deny_transmit", "operates the radio or makes it transmit"),
    ("deny_configure", "disables, configures or keys the radio"),
    (
        "deny_control_query",
        "a control query the read does not need",
    ),
    (
        "deny_not_understood",
        "known, but not understood or not wanted",
    ),
];

/// Why the gate refused a frame. Its text names the kit's refusal and, for a deny entry, the entry's reason. It
/// holds no frame byte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    kit: Option<rigpack_proto::gate::Refusal>,
}

impl Refusal {
    /// The reason of the deny entry that refused the frame, when a deny entry refused it.
    pub fn deny_reason(&self) -> Option<&'static str> {
        match &self.kit {
            Some(rigpack_proto::gate::Refusal::Denied { deny }) => DENY_REASONS
                .iter()
                .find(|(id, _)| id == deny)
                .map(|(_, reason)| *reason),
            _ => None,
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.kit, self.deny_reason()) {
            (Some(kit), Some(reason)) => write!(f, "the gate refused the frame: {kit}: {reason}"),
            (Some(kit), None) => write!(f, "the gate refused the frame: {kit}"),
            (None, _) => f.write_str("the gate refused the frame: the gate rules do not load"),
        }
    }
}

impl std::error::Error for Refusal {}

/// The target of a product id: the name the entries' `targets` use. Every other id gets a target that no entry
/// names, so no entry applies to it.
fn target(product_id: u16) -> &'static str {
    match product_id {
        0x0A11 => "0a11",
        0x0A12 => "0a12",
        _ => "unlisted",
    }
}

type Key = (&'static str, Option<u32>);

/// The gates built so far, one per target and bound. A gate is built from the compiled-in rules only.
fn gates() -> &'static Mutex<HashMap<Key, Gate<HyteraGate>>> {
    static GATES: OnceLock<Mutex<HashMap<Key, Gate<HyteraGate>>>> = OnceLock::new();
    GATES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Ask the kit's gate on the read path whether `frame` may go to the radio of `product_id`. `bound` is the stream
/// length of the prepare answer; without it no block read is admitted. A refused frame must not be sent.
pub fn gate_check(product_id: u16, frame: &[u8], bound: Option<u32>) -> Result<(), Refusal> {
    let key = (target(product_id), bound);
    let mut gates = gates().lock().unwrap_or_else(|e| e.into_inner());
    if !gates.contains_key(&key) {
        if gates.len() >= 64 {
            gates.clear();
        }
        let bounds = bound.map(|b| [(STREAM_LENGTH_BOUND, u64::from(b))]);
        let session = Session {
            opt_ins: &[],
            target: Some(key.0),
            bounds: bounds.as_ref().map_or(&[], |b| b.as_slice()),
        };
        match Gate::<HyteraGate>::new(GatePath::Read, &session) {
            Ok(gate) => {
                gates.insert(key, gate);
            }
            Err(_) => return Err(Refusal { kit: None }),
        }
    }
    match gates.get(&key) {
        Some(gate) => gate
            .check(frame)
            .map(|_| ())
            .map_err(|kit| Refusal { kit: Some(kit) }),
        None => Err(Refusal { kit: None }),
    }
}

/// The number of read allowlist entries that apply to `product_id`.
pub fn allowlist_entry_count(product_id: u16) -> usize {
    let t = target(product_id);
    crate::spec()
        .dictionary("protocol.json")
        .ok()
        .and_then(|v| v.get("read_allowlist"))
        .and_then(|v| v.as_array())
        .map_or(0, |entries| {
            entries
                .iter()
                .filter(|e| {
                    e.get("targets")
                        .and_then(|t| t.as_array())
                        .is_some_and(|ts| ts.iter().any(|x| x.as_str() == Some(t)))
                })
                .count()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_deny_entry_has_a_reason_and_every_reason_an_entry() {
        let value = crate::spec().dictionary("protocol.json").unwrap();
        let ids: Vec<&str> = value["deny"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap())
            .collect();
        for id in &ids {
            assert!(DENY_REASONS.iter().any(|(d, _)| d == id), "{id}");
        }
        for (id, _) in DENY_REASONS {
            assert!(ids.contains(id), "{id}");
        }
    }

    #[test]
    fn every_allowlist_entry_names_the_refinement_and_a_target() {
        let value = crate::spec().dictionary("protocol.json").unwrap();
        for e in value["read_allowlist"].as_array().unwrap() {
            assert_eq!(e["refinement"], ENVELOPE_CHECKSUMS, "{e}");
            assert!(!e["targets"].as_array().unwrap().is_empty(), "{e}");
        }
    }

    #[test]
    fn each_literal_entry_is_a_built_frame_that_the_refinement_accepts() {
        let value = crate::spec().dictionary("protocol.json").unwrap();
        let built = [
            super::super::connect_request(),
            super::super::data_request(0x0205, &[0]),
            super::super::data_request(0x0203, &[0]),
            super::super::data_request(0x0201, &[0]),
            super::super::data_request(0x0201, &[4]),
            super::super::data_request(0x0201, &[9]),
            super::super::data_request(0x01C5, &[0; 17]),
            super::super::data_request(0x01D3, &[0; 9]),
            super::super::data_request(0x01C6, &[0]),
        ];
        let literals: Vec<String> = value["read_allowlist"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["match"]["kind"] == "literal")
            .map(|e| e["match"]["bytes"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(literals.len(), built.len());
        for frame in &built {
            let hex: String = frame.iter().map(|b| format!("{b:02x}")).collect();
            assert!(literals.contains(&hex), "{hex}");
            assert!(envelope_holds(frame));
        }
        assert!(envelope_holds(&super::super::block_request(4660, 256)));
    }
}
