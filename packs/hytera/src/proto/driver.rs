//! The pack's part of the kit's driver, for the identify run only (capability `radio-identity`).
//!
//! The kit's driver opens the device, gates every frame with the pack's read allowlist and runs the pack's identify
//! machine. This module gives the driver nothing else: no image read, no prepared read and no write. Each of those
//! machines is a pack error, and every model has neither the read nor the write allowance. The session has no opt-in,
//! no target and no bound, so no entry that needs a target or a bound applies to the identify run.

use rigpack_io::{Clock, Driver, DriverError, DriverOptions, PacketOpener};
use rigpack_proto::write_policy::ApprovedImage;
use rigpack_proto::{DriverPack, Identity, Machine, ModelAccess, ProtoError, Session};
use rigpack_spec::{Region, Spec};

use super::gate::HyteraGate;

/// The error of every machine that this change does not give to the driver.
fn not_in_this_change(step: &str) -> ProtoError {
    ProtoError::Spec {
        step: step.to_string(),
        message: "the pack runs only the identify of a radio".to_string(),
    }
}

/// The model access of `model` in `spec`. Every model, whatever its status (a verified one too), has neither the
/// read nor the write allowance: the status is kept, and the two allowances are the literal `false`, never derived
/// from the status.
fn access_for(spec: &Spec, model: &str) -> ModelAccess {
    ModelAccess {
        status: spec.model_status(model),
        read: false,
        write: false,
    }
}

impl DriverPack for HyteraGate {
    fn identity(_image: &[u8]) -> Option<Identity> {
        None
    }

    fn model_access(model: &str) -> ModelAccess {
        access_for(crate::spec(), model)
    }

    fn read_machine(_identity: &Identity) -> rigpack_proto::Result<Box<dyn Machine>> {
        Err(not_in_this_change("read"))
    }

    fn prepared_machine(_identity: &Identity) -> rigpack_proto::Result<Box<dyn Machine>> {
        Err(not_in_this_change("prepared_read"))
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
            target: None,
            bounds: &[],
        }
    }

    fn regions(_identity: &Identity) -> &'static [Region] {
        &[]
    }

    fn identify_machine() -> rigpack_proto::Result<Box<dyn Machine>> {
        Ok(Box::new(crate::identity::IdentifyMachine::new()))
    }
}

/// Run the kit's identify over `opener` with the pack's gate and identify machine. The driver uses its default
/// options: no live write, no backup directory.
pub(crate) fn run_identify(
    opener: &mut dyn PacketOpener,
    clock: &mut dyn Clock,
) -> Result<Identity, DriverError> {
    Driver::<HyteraGate>::new(DriverOptions::default()).identify_packets(opener, clock)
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

    #[test]
    fn the_read_machines_are_a_pack_error() {
        let id = identity("SYN-1");
        assert!(matches!(
            HyteraGate::read_machine(&id),
            Err(ProtoError::Spec { .. })
        ));
        assert!(matches!(
            HyteraGate::prepared_machine(&id),
            Err(ProtoError::Spec { .. })
        ));
        assert!(matches!(
            not_in_this_change("write"),
            ProtoError::Spec { step, .. } if step == "write"
        ));
    }

    #[test]
    fn no_model_has_the_read_or_the_write_allowance() {
        for model in ["", "SYN-1", "AA-B1"] {
            let access = HyteraGate::model_access(model);
            assert!(!access.read, "{model}");
            assert!(!access.write, "{model}");
            assert_eq!(access.status, crate::spec().model_status(model));
        }
        for p in crate::identity::FAMILY_PATTERNS {
            let access = HyteraGate::model_access(p.prefix);
            assert!(!access.read && !access.write);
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
    fn a_verified_model_has_neither_allowance() {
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
    fn the_session_is_empty_and_there_is_no_region() {
        let id = identity("SYN-1");
        let session = HyteraGate::session(&id);
        assert!(session.opt_ins.is_empty());
        assert!(session.target.is_none());
        assert!(session.bounds.is_empty());
        assert!(HyteraGate::regions(&id).is_empty());
        assert!(HyteraGate::identity(&[0u8; 16]).is_none());
    }

    #[test]
    fn the_identify_machine_is_the_packs() {
        assert!(HyteraGate::identify_machine().is_ok());
    }
}
