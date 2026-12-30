//! The subcommand `udev-rule` (capability `product-cli`, H13.26 to H13.29): prints the Linux device permission rule
//! that gives the user at the seat access to the USB device of a supported radio.
//!
//! The rule is the tracked file `packaging/linux/70-hydra.rules`, embedded at build time: the product holds no
//! second copy of it. The command opens no device, sends no frame and writes no file.

use rigpack_cli::{Call, CommandSpec, Extension};
use serde_json::json;

/// The file name of the rule. It sorts before `73-seat-late.rules`.
pub const RULE_NAME: &str = "70-hydra.rules";

/// The text of the rule file, embedded at build time.
pub const RULE_TEXT: &str = include_str!("../../packaging/linux/70-hydra.rules");

static UDEV_RULE_SPEC: CommandSpec = CommandSpec {
    name: "udev-rule",
    help: "Print the Linux device permission rule that gives your user access to the radio (prints only; writes no file)",
    args: &[],
    rest: false,
};

/// The subcommand `udev-rule`.
pub struct UdevRule;

impl Extension for UdevRule {
    fn command(&self) -> &CommandSpec {
        &UDEV_RULE_SPEC
    }

    fn run(&self, call: &mut Call) -> u8 {
        if call.json {
            let _ = writeln!(
                call.out,
                "{}",
                json!({"name": RULE_NAME, "text": RULE_TEXT})
            );
        } else {
            let _ = call.out.write_all(RULE_TEXT.as_bytes());
        }
        rigpack_cli::OK
    }
}
