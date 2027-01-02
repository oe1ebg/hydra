//! The user words of the product (capability `product-cli`, H13.21): the one place that maps the pack's internal names
//! to the names that a user reads, and the one place that holds the user messages of the errors that a user can meet.
//!
//! The pack, its dictionary and its specs keep their internal names. Only the output of the three commands uses these
//! words.

use rigpack_io::{DriverError, IoError};
use serde_json::{json, Value};

use hydra_pack::identity::{Family, ModelStatus, RadioIdentity};
use hydra_pack::layout::{LayoutId, DECLARATIONS};

/// The user name of the first series.
const SERIES_FIRST: &str = "HP7/HM7";
/// The user text of a series or a layout that is not known.
const NOT_KNOWN: &str = "not known";
/// The user name of the layouts of the older radios.
const SERIES_OLDER: &str = "older series";

/// The user name of a family: none when the series is not known.
pub fn series_name(family: Family) -> Option<&'static str> {
    match family {
        Family::First => Some(SERIES_FIRST),
        Family::NotKnown => None,
    }
}

/// The series in text: its name, or `not known`.
pub fn series_text(family: Family) -> &'static str {
    series_name(family).unwrap_or(NOT_KNOWN)
}

/// The user name of a layout, from the pack's name of the layout (`not_known` for an image of no known layout).
pub fn layout_name(internal: &str) -> &'static str {
    DECLARATIONS
        .iter()
        .find(|d| d.id.name() == internal)
        .map(|d| layout_user_name(d.id))
        .unwrap_or(NOT_KNOWN)
}

/// The user name of a layout of the pack. The match has no wildcard: a new layout of the pack needs a name here.
fn layout_user_name(id: LayoutId) -> &'static str {
    match id {
        LayoutId::FirstFamily => SERIES_FIRST,
        LayoutId::OlderFamily => SERIES_OLDER,
        LayoutId::OlderVariantA => "older series, variant A",
        LayoutId::OlderVariantB => "older series, variant B",
    }
}

/// The layout of the pack that a user name stands for, or none for `not known`. The pack decides from it whether the
/// layout has tables.
pub fn layout_of_user_name(user: &str) -> Option<LayoutId> {
    DECLARATIONS
        .iter()
        .map(|d| d.id)
        .find(|l| layout_user_name(*l) == user)
}

/// The text of a model status.
pub fn status_text(status: ModelStatus) -> &'static str {
    match status {
        ModelStatus::Verified => "tested with hydra",
        ModelStatus::Unverified | ModelStatus::Unknown => "not tested with hydra yet",
    }
}

/// The short name of the radio: `Hytera ` and the part of the model text before the first `-`, when the series is
/// known; the model text otherwise.
pub fn radio_name(identity: &RadioIdentity) -> String {
    if identity.family == Family::NotKnown {
        return identity.model.clone();
    }
    let short = identity.model.split('-').next().unwrap_or(&identity.model);
    format!("Hytera {short}")
}

/// The longest default MODEL, in characters.
const MODEL_NAME_MAX: usize = 32;

/// The MODEL of a default file name: the radio name without the brand word (the model text for a radio with no such
/// name), cleaned. Every character that is not an ASCII letter, a digit or a hyphen is removed, at most 32 characters
/// stay, and an empty result is `radio`.
pub fn model_file_name(identity: &RadioIdentity) -> String {
    let name = radio_name(identity);
    let base = if identity.family == Family::NotKnown {
        name.as_str()
    } else {
        name.strip_prefix("Hytera ").unwrap_or(&name)
    };
    clean_model(base)
}

/// The cleaning of [`model_file_name`] for a text.
pub fn clean_model(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(MODEL_NAME_MAX)
        .collect();
    if cleaned.is_empty() {
        "radio".to_string()
    } else {
        cleaned
    }
}

/// The size of a file in MB with one decimal, and in bytes. Integer arithmetic only.
pub fn size_text(bytes: usize) -> String {
    let tenths = (bytes as u64 + 50_000) / 100_000;
    format!("{}.{} MB ({bytes} bytes)", tenths / 10, tenths % 10)
}

/// The five lines of an identity.
pub fn identity_text(identity: &RadioIdentity) -> String {
    format!(
        "radio: {}\nmodel text: {}\nseries: {}\nfirmware: {}\nstatus: {}\n",
        radio_name(identity),
        identity.model,
        series_text(identity.family),
        identity.firmware.as_deref().unwrap_or(NOT_KNOWN),
        status_text(identity.model_status),
    )
}

/// The members of an identity in JSON: radio, model, series, firmware and status.
pub fn identity_members(identity: &RadioIdentity) -> serde_json::Map<String, Value> {
    let Value::Object(map) = json!({
        "radio": radio_name(identity),
        "model": identity.model,
        "series": series_name(identity.family),
        "firmware": identity.firmware,
        "status": identity.model_status.name(),
    }) else {
        unreachable!("the value is an object")
    };
    map
}

/// The render document of the pack with the user names: the value of `layout` and, in each layout finding, the value
/// of `layout` and the member `series` in place of `family`.
pub fn user_codeplug(doc: &Value) -> Value {
    let mut doc = doc.clone();
    let Some(map) = doc.as_object_mut() else {
        return doc;
    };
    if let Some(Value::String(l)) = map.get_mut("layout") {
        *l = layout_name(l).to_string();
    }
    if let Some(Value::Array(findings)) = map.get_mut("findings") {
        for f in findings {
            let Some(m) = f.as_object_mut() else { continue };
            if let Some(Value::String(l)) = m.get_mut("layout") {
                *l = layout_name(l).to_string();
            }
            if let Some(Value::String(family)) = m.remove("family") {
                let series = if family == "first family" {
                    SERIES_FIRST
                } else {
                    SERIES_OLDER
                };
                m.insert("series".to_string(), Value::String(series.to_string()));
            }
        }
    }
    doc
}

// ---- the messages of the errors ---------------------------------------------------------------------------------------

/// The user message for `no device found`.
pub const MSG_NO_DEVICE: &str =
    "No supported Hytera radio found. Switch the radio on and connect it by USB.";
/// The user message for a USB interface that another program holds.
pub const MSG_IN_USE: &str =
    "The radio is in use by another program. Close the other program and try again.";
/// The user message for a USB device that the operating system does not let the user use.
pub const MSG_NO_PERMISSION: &str = "hydra has no permission to use the USB device of the radio. Give your user access to the device (on Linux with a device permission rule) and try again. Run `hydra udev-rule` for the rule that gives your user access.";
/// The user message for a radio that does not answer.
pub const MSG_NO_ANSWER: &str = "The radio did not answer. Check that the radio is switched on and that the USB cable is connected, then try again.";
/// The user message for several supported radios on the USB.
pub const MSG_SEVERAL: &str =
    "Several supported Hytera radios are connected. Connect only one radio and try again. Nothing was read.";
const MSG_STOPPED: &str = "The read was stopped. No file was saved.";
const MSG_NORMAL_USE: &str = "The radio can be used normally.";
const MSG_OFF_ON: &str = "Switch the radio off and on before you use it again.";

/// The message for a model that is not tested with hydra yet.
pub fn msg_untested(model: &str) -> String {
    format!("The model {model} is not tested with hydra yet. To read it anyway, repeat the command with --allow-untested-model.")
}

/// The message for a radio whose series is not known.
pub const MSG_SERIES_NOT_KNOWN: &str = "hydra cannot read this radio: its series is not known. hydra reads only radios of the series HP7/HM7. Nothing was read.";

/// The detail for a radio whose series is not known.
pub fn detail_series_not_known(model: &str) -> String {
    format!("the series of the model text {model} is not known")
}

/// The message for a default file name that is taken in all 99 forms.
pub fn msg_names_taken(model: &str) -> String {
    format!("The file names {model}.img to {model}_99.img exist already. hydra never overwrites a file. Give the name of a new file.")
}

/// The message for an OUT file that exists.
pub fn msg_out_exists(out: &str) -> String {
    format!("The file {out} exists already. hydra never overwrites a file. Give the name of a new file.")
}

fn failure_timeout(error: &DriverError) -> bool {
    match error {
        DriverError::MachineFailed { failure, .. } => failure.reason.code() == "timeout",
        DriverError::Left { error, .. } => failure_timeout(error),
        _ => false,
    }
}

fn inner(error: &DriverError) -> &DriverError {
    match error {
        DriverError::Left { error, .. } => inner(error),
        other => other,
    }
}

/// The user message of a driver error that a user can meet, or none for an error that keeps its text.
pub fn driver_message(error: &DriverError) -> Option<String> {
    match inner(error) {
        DriverError::Io(IoError::DeviceNotFound { .. }) => Some(MSG_NO_DEVICE.to_string()),
        DriverError::Io(IoError::InterfaceHeld { .. }) => Some(MSG_IN_USE.to_string()),
        DriverError::Io(IoError::UsbPermissionDenied { .. }) => Some(MSG_NO_PERMISSION.to_string()),
        DriverError::Io(IoError::AmbiguousDevice { .. }) => Some(MSG_SEVERAL.to_string()),
        DriverError::Io(IoError::Timeout) => Some(MSG_NO_ANSWER.to_string()),
        other if failure_timeout(other) => Some(MSG_NO_ANSWER.to_string()),
        DriverError::Interrupted => {
            let sentence = match error.leave() {
                None | Some(rigpack_io::LeaveOutcome::Answered) => MSG_NORMAL_USE,
                Some(_) => MSG_OFF_ON,
            };
            Some(format!("{MSG_STOPPED} {sentence}"))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(model: &str, family: Family, status: ModelStatus) -> RadioIdentity {
        RadioIdentity {
            model: model.to_string(),
            firmware: None,
            family,
            model_status: status,
        }
    }

    // REQ-1
    #[test]
    fn the_names_map_to_the_user_words() {
        assert_eq!(series_name(Family::First), Some("HP7/HM7"));
        assert_eq!(series_name(Family::NotKnown), None);
        assert_eq!(series_text(Family::NotKnown), "not known");
        assert_eq!(layout_name("first_family"), "HP7/HM7");
        assert_eq!(layout_name("older_family"), "older series");
        assert_eq!(layout_name("older_variant_a"), "older series, variant A");
        assert_eq!(layout_name("older_variant_b"), "older series, variant B");
        assert_eq!(layout_name("not_known"), "not known");
        assert_eq!(status_text(ModelStatus::Verified), "tested with hydra");
        assert_eq!(
            status_text(ModelStatus::Unverified),
            "not tested with hydra yet"
        );
        assert_eq!(
            status_text(ModelStatus::Unknown),
            "not tested with hydra yet"
        );
        assert_eq!(
            layout_of_user_name("older series"),
            Some(LayoutId::OlderFamily)
        );
        assert_eq!(layout_of_user_name("not known"), None);
    }

    // REQ-3
    #[test]
    fn several_radios_have_a_message_without_a_number() {
        let error = DriverError::Io(IoError::AmbiguousDevice {
            vendor_id: 0x1234,
            product_id: 0x5678,
            count: 2,
        });
        let message = driver_message(&error).unwrap();
        assert_eq!(message, MSG_SEVERAL);
        assert!(!message.chars().any(|c| c.is_ascii_digit()));
    }

    // REQ-1
    #[test]
    fn the_size_is_in_tenths_of_a_megabyte() {
        assert_eq!(size_text(4_584_421), "4.6 MB (4584421 bytes)");
        assert_eq!(size_text(49_999), "0.0 MB (49999 bytes)");
        assert_eq!(size_text(50_000), "0.1 MB (50000 bytes)");
        assert_eq!(size_text(0), "0.0 MB (0 bytes)");
    }

    // REQ-1
    #[test]
    fn the_radio_name_follows_the_series() {
        let known = identity(
            "HP785-000G0000-MB00DC-Uv-0-G",
            Family::First,
            ModelStatus::Verified,
        );
        assert_eq!(radio_name(&known), "Hytera HP785");
        let whole = identity("HP785", Family::First, ModelStatus::Verified);
        assert_eq!(radio_name(&whole), "Hytera HP785");
        let other = identity("XY-1-2", Family::NotKnown, ModelStatus::Unknown);
        assert_eq!(radio_name(&other), "XY-1-2");
    }

    // REQ-2
    #[test]
    fn the_default_model_name_is_cleaned() {
        let known = identity("HP785-SYN-A", Family::First, ModelStatus::Verified);
        assert_eq!(model_file_name(&known), "HP785");
        let odd = identity("AB/C D.E", Family::NotKnown, ModelStatus::Unknown);
        assert_eq!(model_file_name(&odd), "ABCDE");
        let long = identity(&"A".repeat(40), Family::NotKnown, ModelStatus::Unknown);
        assert_eq!(model_file_name(&long), "A".repeat(32));
        let none = identity("/ .", Family::NotKnown, ModelStatus::Unknown);
        assert_eq!(model_file_name(&none), "radio");
    }
}
