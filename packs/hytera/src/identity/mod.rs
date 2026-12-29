//! The identity of a radio (capability `radio-identity`): the identify run, the family and the model status.
//!
//! One public function, [`identify`], runs the kit's identify over the kit's packet opener. It sends the six frames of
//! the declared identify sequence, checks every answer and shows the model, the firmware (not known in this change),
//! the family and the model status. It enters no read mode and writes nothing. Every other value of an identity
//! answer is private: it is checked and dropped, and no result, error or debug text holds it.

mod machine;

use rigpack_codec::Spec;
use rigpack_io::{Clock, DriverError, PacketOpener};
use rigpack_proto::Identity;

pub(crate) use machine::IdentifyMachine;

/// The family of a radio, decided from its model text before any read mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// The first family.
    First,
    /// No pattern matches, or patterns contradict each other.
    NotKnown,
}

impl Family {
    /// The name that the program shows.
    pub fn name(self) -> &'static str {
        match self {
            Family::First => "first",
            Family::NotKnown => "not known",
        }
    }
}

/// The verification status of a model: from the models list of the pack's version declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelStatus {
    /// Listed and verified.
    Verified,
    /// Listed, not verified.
    Unverified,
    /// Not listed.
    Unknown,
}

impl ModelStatus {
    /// The name that the program shows.
    pub fn name(self) -> &'static str {
        match self {
            ModelStatus::Verified => "verified",
            ModelStatus::Unverified => "unverified",
            ModelStatus::Unknown => "unknown",
        }
    }
}

/// The result of an identify run: only these four values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadioIdentity {
    /// The model text of the radio.
    pub model: String,
    /// The firmware text, or `None` when it is not known.
    pub firmware: Option<String>,
    /// The family.
    pub family: Family,
    /// The status of the model.
    pub model_status: ModelStatus,
}

/// The field of the identity that a family pattern looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The model text.
    Model,
    /// The firmware text.
    Firmware,
}

/// What a matching pattern says about the family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The radio is of the first family.
    First,
    /// The radio is not of the first family.
    NotFirst,
}

/// How well a pattern is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    /// Seen on real radios.
    Confirmed,
    /// Not seen on a real radio yet.
    Unconfirmed,
}

/// One pattern of the family decision: a text prefix of one field, and the verdict when it matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FamilyPattern {
    /// The field that the pattern looks at.
    pub field: Field,
    /// The text that the field starts with.
    pub prefix: &'static str,
    /// The verdict of a match.
    pub verdict: Verdict,
    /// How well the pattern is known.
    pub confidence: Confidence,
    /// The kind of the source: `radio` for a real radio.
    pub source: &'static str,
}

/// The patterns that the pack declares. No pattern of the older family is declared.
pub const FAMILY_PATTERNS: &[FamilyPattern] = &[
    FamilyPattern {
        field: Field::Model,
        prefix: "HP785-",
        verdict: Verdict::First,
        confidence: Confidence::Confirmed,
        source: "radio",
    },
    FamilyPattern {
        field: Field::Model,
        prefix: "HM785-",
        verdict: Verdict::First,
        confidence: Confidence::Confirmed,
        source: "radio",
    },
];

/// The family that `patterns` decide for the model text and the firmware text. It is the first family when at least
/// one pattern with the verdict first matches and no pattern with another verdict matches. Otherwise it is not known:
/// no match, or patterns that contradict each other. Nothing else (the product id, the user) takes part.
pub fn decide_family(patterns: &[FamilyPattern], model: &str, firmware: Option<&str>) -> Family {
    let matches = |p: &&FamilyPattern, verdict: Verdict| {
        let text = match p.field {
            Field::Model => Some(model),
            Field::Firmware => firmware,
        };
        p.verdict == verdict && text.is_some_and(|t| t.starts_with(p.prefix))
    };
    let first = patterns.iter().any(|p| matches(&p, Verdict::First));
    let contradicted = patterns.iter().any(|p| matches(&p, Verdict::NotFirst));
    if first && !contradicted {
        Family::First
    } else {
        Family::NotKnown
    }
}

/// The family of a model text by the declared patterns.
pub fn family_of(model: &str, firmware: Option<&str>) -> Family {
    decide_family(FAMILY_PATTERNS, model, firmware)
}

/// The status of `model` in the models list of the version declaration of `spec`, by an exact compare.
pub fn model_status_in(spec: &Spec, model: &str) -> ModelStatus {
    match format!("{:?}", spec.model_status(model)).as_str() {
        "Verified" => ModelStatus::Verified,
        "Unverified" => ModelStatus::Unverified,
        _ => ModelStatus::Unknown,
    }
}

/// The status of `model` by the pack's own declaration.
pub fn model_status(model: &str) -> ModelStatus {
    model_status_in(crate::spec(), model)
}

/// True when every character of `text` is printable ASCII (space to `~`).
fn printable_ascii(text: &str) -> bool {
    text.chars().all(|c| matches!(c, ' '..='~'))
}

/// The result for an identity that the identify machine gave. The firmware is not known when its text is empty or not
/// printable ASCII.
pub fn describe(identity: &Identity) -> RadioIdentity {
    let firmware = Some(identity.firmware.as_str())
        .filter(|f| !f.is_empty() && printable_ascii(f))
        .map(str::to_string);
    RadioIdentity {
        family: family_of(&identity.model, firmware.as_deref()),
        model_status: model_status(&identity.model),
        model: identity.model.clone(),
        firmware,
    }
}

/// Run the identify of the radio behind `opener`. The kit's driver opens one device, gates the six frames of the
/// identify run and ends at the first failure. There is no retry and no partial identity. The error names the step.
pub fn identify(
    opener: &mut dyn PacketOpener,
    clock: &mut dyn Clock,
) -> Result<RadioIdentity, DriverError> {
    crate::proto::run_identify_with(opener, clock, None).map(|identity| describe(&identity))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(prefix: &'static str, verdict: Verdict) -> FamilyPattern {
        FamilyPattern {
            field: Field::Model,
            prefix,
            verdict,
            confidence: Confidence::Unconfirmed,
            source: "synthetic",
        }
    }

    #[test]
    fn a_synthetic_list_decides_the_family() {
        let list = [
            pattern("AA-", Verdict::First),
            pattern("AA-B", Verdict::NotFirst),
        ];
        assert_eq!(decide_family(&list, "AA-1", None), Family::First);
        assert_eq!(decide_family(&list, "CC-1", None), Family::NotKnown);
        assert_eq!(decide_family(&list, "AA-B1", None), Family::NotKnown);
        assert_eq!(decide_family(&[], "AA-1", None), Family::NotKnown);
    }

    #[test]
    fn a_firmware_pattern_looks_at_the_firmware_only() {
        let list = [FamilyPattern {
            field: Field::Firmware,
            ..pattern("Z", Verdict::First)
        }];
        assert_eq!(decide_family(&list, "Z1", None), Family::NotKnown);
        assert_eq!(decide_family(&list, "Q", Some("Z1")), Family::First);
    }

    #[test]
    fn the_declared_patterns_are_confirmed_radio_patterns() {
        let prefixes: Vec<&str> = FAMILY_PATTERNS.iter().map(|p| p.prefix).collect();
        assert_eq!(prefixes, ["HP785-", "HM785-"]);
        for p in FAMILY_PATTERNS {
            assert_eq!(p.confidence, Confidence::Confirmed);
            assert_eq!(p.source, "radio");
            assert_eq!(p.verdict, Verdict::First);
        }
    }
}
