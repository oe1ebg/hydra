//! The pack's part of the kit's driver: the identify run (capability `radio-identity`) and the prepared-announced read
//! of a first-family codeplug (capability `codeplug-read`).
//!
//! The kit's driver opens the device, gates every frame with the pack's read allowlist and runs the pack's machines.
//! The pack gives it the identify machine and the prepared read machine over the pack's read hooks. The plain read and
//! the write machine are pack errors. A model has the read allowance only when its text is of the first family, and
//! no model has the write allowance. The read session has the target `0a11` and the static bound of the stream length,
//! which the kit narrows to the stream length that the prepare answer announces. The identify run uses the kit's empty
//! session.

use std::path::Path;

use rigpack_io::{Clock, Driver, DriverError, DriverOptions, Interrupt, PacketOpener, ReadImage};
use rigpack_proto::plan::Protocol;
use rigpack_proto::prepared_read::PreparedRead;
use rigpack_proto::write_policy::ApprovedImage;
use rigpack_proto::{DriverPack, Identity, Machine, ModelAccess, ProtoError, ReadMode, Session};
use rigpack_spec::{Region, Spec};

use super::gate::{HyteraGate, STREAM_LENGTH_BOUND};
use crate::identity::{family_of, Family};

/// The gate target of the read session: the product id 0x0A11.
pub(crate) const READ_TARGET: &str = "0a11";

/// The static bound of the read session: the largest stream length that the declaration accepts (16 MiB). The kit
/// narrows it to the stream length of the prepare answer.
pub(crate) const STREAM_LENGTH_MAX: u64 = 16 << 20;

/// The bounds of the read session.
const READ_BOUNDS: &[(&str, u64)] = &[(STREAM_LENGTH_BOUND, STREAM_LENGTH_MAX)];

/// The error of every machine that the pack does not give to the driver.
fn not_in_this_change(step: &str) -> ProtoError {
    ProtoError::Spec {
        step: step.to_string(),
        message: "the pack runs only the identify and the prepared read of a radio".to_string(),
    }
}

/// The model access of `model` in `spec`. The read allowance holds exactly for a model text of the first family; the
/// family comes from the declared patterns only. The write allowance is the literal `false` for every model. The
/// status is kept as the version dictionary gives it; neither allowance is derived from it.
fn access_for(spec: &Spec, model: &str) -> ModelAccess {
    ModelAccess {
        status: spec.model_status(model),
        read: family_of(model, None) == Family::First,
        write: false,
    }
}

impl DriverPack for HyteraGate {
    fn spec() -> &'static Spec {
        crate::spec()
    }

    fn identity(image: &[u8]) -> Option<Identity> {
        crate::read::stream_identity(image)
    }

    fn model_access(model: &str) -> ModelAccess {
        access_for(crate::spec(), model)
    }

    fn read_machine(_identity: &Identity) -> rigpack_proto::Result<Box<dyn Machine>> {
        Err(not_in_this_change("read"))
    }

    fn prepared_machine(_identity: &Identity) -> rigpack_proto::Result<Box<dyn Machine>> {
        let protocol = Protocol::from_spec(crate::spec())?;
        let machine = PreparedRead::read(&protocol, crate::read::ReadHooks::new())?;
        Ok(Box::new(machine))
    }

    fn write_machine(
        _identity: &Identity,
        _image: ApprovedImage,
    ) -> rigpack_proto::Result<Box<dyn Machine>> {
        Err(not_in_this_change("write"))
    }

    fn session(_identity: &Identity) -> Session<'_> {
        Session {
            opt_ins: &[],
            target: Some(READ_TARGET),
            bounds: READ_BOUNDS,
        }
    }

    fn regions(_identity: &Identity) -> &'static [Region] {
        &[]
    }

    fn identify_machine() -> rigpack_proto::Result<Box<dyn Machine>> {
        Ok(Box::new(crate::identity::IdentifyMachine::new()))
    }
}

/// Run the kit's identify over `opener` with the pack's gate and identify machine. With an `interrupt` handle the
/// kit's interruptible entry runs; without one, the plain entry. The driver uses its default options: no live write,
/// no backup directory.
pub(crate) fn run_identify_with(
    opener: &mut dyn PacketOpener,
    clock: &mut dyn Clock,
    interrupt: Option<&mut dyn Interrupt>,
) -> Result<Identity, DriverError> {
    let driver = Driver::<HyteraGate>::new(DriverOptions::default());
    match interrupt {
        Some(handle) => driver.identify_packets_interruptible(opener, clock, handle),
        None => driver.identify_packets(opener, clock),
    }
}

/// Run the kit's prepared-announced read of the radio of `identity` over `opener`. The kit runs the pack's prepared
/// machine: the discard window, connect, enter, prepare, the block reads and leave, each frame through the gate of the
/// read session. It compares the model of the stream with `identity` and saves the packed stream and its sidecar in
/// `backup_dir`. With an `interrupt` handle the kit's interruptible entry runs; without one, the plain entry. The
/// driver is a dry run: it never writes to the radio.
pub(crate) fn run_read(
    opener: &mut dyn PacketOpener,
    clock: &mut dyn Clock,
    interrupt: Option<&mut dyn Interrupt>,
    identity: &Identity,
    backup_dir: &Path,
) -> Result<ReadImage, DriverError> {
    let driver = Driver::<HyteraGate>::new(DriverOptions {
        backup_dir: Some(backup_dir.to_path_buf()),
        ..DriverOptions::default()
    });
    let mode = ReadMode::PreparedAnnounced;
    match interrupt {
        Some(handle) => {
            driver.read_packets_with_interruptible(identity, mode, opener, clock, handle)
        }
        None => driver.read_packets_with(identity, mode, opener, clock),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rigpack_spec::ModelStatus;

    fn identity(model: &str) -> Identity {
        Identity {
            model: model.to_string(),
            firmware: String::new(),
            size: 0,
        }
    }

    /// A model text of the first family, built from a declared pattern.
    fn first_family_text() -> String {
        format!("{}SYN", crate::identity::FAMILY_PATTERNS[0].prefix)
    }

    #[test]
    fn the_plain_read_machine_is_a_pack_error_and_the_prepared_one_builds() {
        let id = identity(&first_family_text());
        assert!(matches!(
            HyteraGate::read_machine(&id),
            Err(ProtoError::Spec { step, .. }) if step == "read"
        ));
        assert!(HyteraGate::prepared_machine(&id).is_ok());
        assert!(HyteraGate::prepared_machine(&identity("SYN-1")).is_ok());
    }

    #[test]
    fn the_declaration_feeds_the_prepared_read() {
        let protocol = Protocol::from_spec(crate::spec()).unwrap();
        let decl = protocol
            .prepared_read()
            .expect("a prepared read is declared");
        assert_eq!(decl.connect_step.as_deref(), Some("connect"));
        assert_eq!(decl.discard_ms, Some(50));
        assert_eq!(decl.enter_step.as_deref(), Some("enter"));
        assert_eq!(decl.leave_step.as_deref(), Some("leave"));
        assert_eq!(decl.max_size as u64, STREAM_LENGTH_MAX);
    }

    /// Hooks that declare no connect frame, while the declaration has the connect step.
    struct NoConnect(crate::read::ReadHooks);

    impl rigpack_proto::PreparedHooks for NoConnect {
        fn prepare_frame(&self) -> Vec<u8> {
            self.0.prepare_frame()
        }
        fn prepare_answer(
            &self,
            frame: &[u8],
        ) -> Result<Vec<u8>, rigpack_proto::machine::AnswerError> {
            self.0.prepare_answer(frame)
        }
        fn block_frame(&self, address: u32, length: usize) -> Vec<u8> {
            self.0.block_frame(address, length)
        }
        fn block_answer(
            &self,
            address: u32,
            length: usize,
            frame: &[u8],
        ) -> Result<Vec<u8>, rigpack_proto::machine::AnswerError> {
            self.0.block_answer(address, length, frame)
        }
        fn enter_frame(&self) -> Option<Vec<u8>> {
            self.0.enter_frame()
        }
        fn enter_answer(&self, frame: &[u8]) -> Result<(), rigpack_proto::machine::AnswerError> {
            self.0.enter_answer(frame)
        }
        fn leave_frame(&self) -> Option<Vec<u8>> {
            self.0.leave_frame()
        }
        fn leave_answer(&self, frame: &[u8]) -> Result<(), rigpack_proto::machine::AnswerError> {
            self.0.leave_answer(frame)
        }
        fn size_bound(&self) -> Option<&'static str> {
            self.0.size_bound()
        }
    }

    #[test]
    fn the_kit_refuses_hooks_without_the_connect_frame() {
        let protocol = Protocol::from_spec(crate::spec()).unwrap();
        let refused = PreparedRead::read(&protocol, NoConnect(crate::read::ReadHooks::new()));
        assert!(matches!(refused, Err(ProtoError::Spec { .. })));
    }

    #[test]
    fn only_first_family_texts_have_the_read_allowance() {
        for model in ["", "SYN-1", "AA-B1"] {
            let access = HyteraGate::model_access(model);
            assert!(!access.read, "{model}");
            assert!(!access.write, "{model}");
            assert_eq!(access.status, crate::spec().model_status(model));
        }
        for p in crate::identity::FAMILY_PATTERNS {
            for model in [p.prefix.to_string(), format!("{}SYN", p.prefix)] {
                let access = HyteraGate::model_access(&model);
                assert!(access.read, "{model}");
                assert!(!access.write, "{model}");
            }
        }
    }

    /// The pack's spec with a synthetic version dictionary that lists one verified and one unverified model.
    fn spec_with_models() -> Spec {
        let mut version: serde_json::Value =
            serde_json::from_str(include_str!("../../spec/version.json")).unwrap();
        version["models"] = serde_json::json!([
            { "code": "SYN-V", "verified": true },
            { "code": "SYN-U", "verified": false },
        ]);
        let version: &'static str = Box::leak(version.to_string().into_boxed_str());
        let files: &'static [(&'static str, &'static str)] = Box::leak(Box::new([
            ("fields.json", include_str!("../../spec/fields.json")),
            ("version.json", version),
            ("protocol.json", include_str!("../../spec/protocol.json")),
        ]));
        Spec::new(files).expect("the synthetic spec is valid")
    }

    #[test]
    fn the_status_gives_no_allowance() {
        let spec = spec_with_models();
        for (model, status) in [
            ("SYN-V", ModelStatus::Verified),
            ("SYN-U", ModelStatus::Unverified),
            ("SYN-X", ModelStatus::Unknown),
        ] {
            let access = access_for(&spec, model);
            assert_eq!(access.status, status, "{model}");
            assert!(!access.read, "{model}");
            assert!(!access.write, "{model}");
        }
        // A first-family text has the read allowance whatever its status, and never the write allowance.
        let first = first_family_text();
        let access = access_for(&spec, &first);
        assert_eq!(access.status, ModelStatus::Unknown);
        assert!(access.read && !access.write);
    }

    #[test]
    fn the_verified_models_of_the_pack_have_the_read_allowance_and_no_write_allowance() {
        const LISTED: [&str; 2] = [
            "HP785-000G0000-MB00DC-Uv-0-G",
            "HM785-000G000D-0B00DC-Uv-H-K",
        ];
        for model in LISTED {
            // The pack's own declaration, through the hook that the kit's driver calls.
            let access = HyteraGate::model_access(model);
            assert_eq!(access.status, ModelStatus::Verified, "{model}");
            assert!(access.read, "{model}");
            assert!(!access.write, "{model}");
            // The same result from the pack's spec directly.
            let direct = access_for(crate::spec(), model);
            assert_eq!(direct.status, ModelStatus::Verified, "{model}");
            assert!(direct.read && !direct.write, "{model}");
        }
    }

    #[test]
    fn the_write_machine_is_a_pack_error() {
        // The kit's `ApprovedImage` has no public constructor, so `write_machine` cannot be called here. This checks
        // its body in the source, and the error that the body gives.
        let source = include_str!("driver.rs");
        let body = source
            .split_once("fn write_machine(")
            .and_then(|(_, rest)| rest.split_once('{'))
            .and_then(|(_, rest)| rest.split_once('}'))
            .map(|(body, _)| body.trim());
        assert_eq!(body, Some(r#"Err(not_in_this_change("write"))"#));
        assert!(matches!(
            not_in_this_change("write"),
            ProtoError::Spec { step, .. } if step == "write"
        ));
    }

    #[test]
    fn the_read_session_has_the_target_and_the_bound() {
        let id = identity(&first_family_text());
        let session = HyteraGate::session(&id);
        assert!(session.opt_ins.is_empty());
        assert_eq!(session.target, Some("0a11"));
        assert_eq!(session.bounds, &[(STREAM_LENGTH_BOUND, 16u64 << 20)]);
        assert!(HyteraGate::regions(&id).is_empty());
        assert!(HyteraGate::identity(&[0u8; 16]).is_none());
    }

    #[test]
    fn the_identify_machine_is_the_packs() {
        assert!(HyteraGate::identify_machine().is_ok());
    }
}
