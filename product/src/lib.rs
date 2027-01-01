//! The product of hydra (capability `product-cli`): the kit's command line layer with four read-only commands of the
//! Hytera pack: `radio-info` and `radio-read` for a connected radio, `show` for a file and `udev-rule`, which prints
//! the Linux device permission rule (module [`udev`]).
//!
//! The product has no radio of its own in the kit's sense (`radios` is empty), so every built-in radio command refuses
//! before it opens a device. Its kit holds no file format, so no built-in file command decodes an image. One kit gap
//! stays open: the error of `capture export` quotes a part of a file that is not a capture (`product-cli` H13.3).
//!
//! `radio-info` is a kit extension: it runs the pack's identify function with the product's opener (the kit's USB opener with the pack's USB
//! declaration), and shows the radio,
//! the model text, the series, the firmware and the status. It is not offered over MCP. `show` is in the module [`show`], and
//! `radio-read` in the module [`read`].

pub mod document;
pub mod names;
pub mod read;
pub mod show;
pub mod udev;

use rigpack_cli::{Call, CommandSpec, Extension, Product};
use rigpack_codec::Kit;
use rigpack_io::report::{error_json, exit_of_code};
use rigpack_io::usb::UsbOpener;
use rigpack_io::{Clock, DriverError, PacketOpener, SystemClock};
use serde_json::json;

use hydra_pack::identity::{identify, RadioIdentity};

/// The kit of the product: no pack, so no file format and no pack type for the file commands.
pub static KIT: Kit = Kit::new(&[]);

static RADIO_INFO_SPEC: CommandSpec = CommandSpec {
    name: "radio-info",
    help: "Show the connected radio: name, model text, series, firmware and status (read-only)",
    args: &[],
    rest: false,
};

/// The opener of the system: the kit's opener over the USB stack, with the pack's declaration.
fn system_open() -> Box<dyn PacketOpener> {
    Box::new(UsbOpener::system(
        hydra_pack::usb_settings().clone(),
        Box::new(SystemClock),
    ))
}

/// The subcommand `radio-info`.
pub struct RadioInfo {
    open: fn() -> Box<dyn PacketOpener>,
}

impl RadioInfo {
    /// The command with the opener `open`, which a test replaces by a fake one.
    pub const fn with_opener(open: fn() -> Box<dyn PacketOpener>) -> RadioInfo {
        RadioInfo { open }
    }

    /// The command with the product's opener (the kit's USB opener with the pack's USB declaration).
    pub const fn system() -> RadioInfo {
        RadioInfo::with_opener(system_open)
    }
}

/// The text of an identity: five lines (radio, model text, series, firmware, status).
pub fn identity_text(identity: &RadioIdentity) -> String {
    names::identity_text(identity)
}

/// The JSON of an identity: one object with exactly five members.
pub fn identity_json(identity: &RadioIdentity) -> serde_json::Value {
    serde_json::Value::Object(names::identity_members(identity))
}

/// Report a driver error: a user message and the kit's text as detail for the errors that a user can meet, the kit's
/// text alone for the others. The exit code is the one that the kit gives for the code of the error.
fn failed(call: &mut Call, error: &DriverError) -> u8 {
    let message = names::driver_message(error);
    if call.json {
        let mut v = error_json(error);
        if let (Some(message), Some(o)) = (&message, v.as_object_mut()) {
            o.insert("detail".to_string(), json!(error.to_string()));
            o.insert("message".to_string(), json!(message));
        }
        let _ = writeln!(call.out, "{v}");
    } else if let Some(message) = message {
        let _ = writeln!(call.err, "error: {message}");
        let _ = writeln!(call.err, "detail: {error}");
    } else {
        let _ = writeln!(call.err, "error: {error}");
    }
    exit_of_code(error.code())
}

/// The help on a bare call (`product-cli` H13.31): when `args` hold only the program name, run the kit with the program
/// name and `--help` and return the exit code. Any other call gives none, so the kit's own `main` handles it. This
/// bridge goes when the kit offers a help on a bare call to a product.
pub fn bare_call_help(
    product: &Product,
    args: &[String],
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> Option<u8> {
    match args {
        [program] => Some(rigpack_cli::run(
            product,
            &[program.clone(), "--help".to_string()],
            out,
            err,
        )),
        _ => None,
    }
}

/// Run the identify with `opener` and `clock` and report the result.
pub fn run_radio_info(call: &mut Call, opener: &mut dyn PacketOpener, clock: &mut dyn Clock) -> u8 {
    match identify(opener, clock) {
        Ok(identity) => {
            if call.json {
                let _ = writeln!(call.out, "{}", identity_json(&identity));
            } else {
                let _ = call.out.write_all(identity_text(&identity).as_bytes());
            }
            rigpack_cli::OK
        }
        Err(error) => failed(call, &error),
    }
}

impl Extension for RadioInfo {
    fn command(&self) -> &CommandSpec {
        &RADIO_INFO_SPEC
    }

    fn run(&self, call: &mut Call) -> u8 {
        let mut opener = (self.open)();
        run_radio_info(call, &mut *opener, &mut SystemClock)
    }
}

static RADIO_INFO: RadioInfo = RadioInfo::system();
static SHOW: show::Show = show::Show;
static RADIO_READ: read::RadioRead = read::RadioRead;
static UDEV_RULE: udev::UdevRule = udev::UdevRule;

/// The product: the name, the version, the empty kit, the four commands and no radio.
pub static PRODUCT: Product = Product {
    name: "hydra",
    version: env!("CARGO_PKG_VERSION"),
    about: "Hytera radios on the rigpack kit",
    kit: &KIT,
    extensions: &[&RADIO_INFO, &SHOW, &RADIO_READ, &UDEV_RULE],
    radios: &[],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_run_exits_with_the_kits_code_of_the_error() {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut call = Call {
            kit: &KIT,
            json: false,
            values: &Default::default(),
            out: &mut out,
            err: &mut err,
        };
        // Not an identify error, but one that the kit does not give the code 1.
        let refusal = DriverError::ImageSizePlan {
            model: "SYN-1".to_string(),
            image: 1,
            plan: 2,
        };
        assert_eq!(failed(&mut call, &refusal), 4);
        assert_eq!(failed(&mut call, &DriverError::ImageUnknown), 1);
    }
}
