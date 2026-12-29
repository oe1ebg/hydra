//! The Hytera pack. Each capability arrives with its OpenSpec change (openspec/project.md).
//!
//! Now it holds the USB declaration of the known radios (capability `usb-discovery`), the vendor file format
//! (capability `vendor-file`, module `file`), the directory inside an image (capability `image-directory`,
//! module `image`), the layout of an image (capability `layout-resolution`, module `layout`), the hidden secret
//! and private ranges (capability `secret-data`, module `secret`), the tables of the first family (capability
//! `codeplug-tables`, module `tables`), the frame layers and the read allowlist of the read path (capabilities
//! `frame-protocol` and `read-gate`, module `proto`) and the identify run with the family and the model status
//! (capability `radio-identity`, module `identity`). The pack opens no device and
//! sends no frame itself: the kit's opener applies the USB declaration when a session starts, and every frame
//! goes through the kit's gate. The other modules work on byte buffers only.

pub mod file;
pub mod identity;
pub mod image;
pub mod layout;
pub mod proto;
pub mod read;
pub mod secret;
pub mod tables;
pub mod unpack;

use std::sync::OnceLock;

use rigpack_io::usb::UsbOpener;
use rigpack_io::Clock;
use rigpack_proto::{Protocol, UsbSettings};

// The pack builds against the pinned kit from its first commit.
pub use rigpack_codec as kit;
use rigpack_codec::{embed_spec, Spec};

/// The spec of the pack, built from the files of `spec/`.
pub fn spec() -> &'static Spec {
    static SPEC: OnceLock<Spec> = OnceLock::new();
    SPEC.get_or_init(|| {
        embed_spec!("../spec", ["fields.json", "version.json", "protocol.json"])
            .expect("the spec of the pack is valid")
    })
}

/// The USB declaration of the pack: the vendor id and the table of known product ids with their interface and
/// endpoints. It is the one the kit's opener applies.
pub fn usb_settings() -> &'static UsbSettings {
    static USB: OnceLock<UsbSettings> = OnceLock::new();
    USB.get_or_init(|| {
        let protocol = Protocol::from_spec(spec()).expect("the protocol of the pack is valid");
        protocol
            .usb()
            .expect("the protocol of the pack declares usb")
            .clone()
    })
}

/// The kit's opener over the system USB stack, with the declaration of the pack. Opening a device sends no frame.
pub fn system_opener(clock: Box<dyn Clock>) -> UsbOpener {
    UsbOpener::system(usb_settings().clone(), clock)
}
