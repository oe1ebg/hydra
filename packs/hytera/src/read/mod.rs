//! The read of the codeplug of a first-family radio (capability `codeplug-read`).
//!
//! One public function, [`read_codeplug`], runs the identify of the pack, decides from the family and the model status
//! whether the read may start, and then runs the kit's prepared-announced read over a second open of the device. The
//! kit's driver saves the packed stream and its sidecar in the backup folder that the caller gives; the pack unpacks
//! the stream in memory, checks it and returns the bare image. The pack has no loop, retry or leave code of its own:
//! the kit's machine runs the steps, repeats a block read at most twice and sends the leave frame. The read has no
//! write path. No error and no text holds a payload byte, a codeplug content or a private identity value.

mod hooks;

use std::fmt;
use std::path::{Path, PathBuf};

use rigpack_io::{Clock, DriverError, Interrupt, PacketOpener};
pub use rigpack_proto::UsbSettings;

use crate::identity::{describe, Family, ModelStatus, RadioIdentity};
use crate::image::{read_directory, DirectoryError};
use crate::proto::{run_identify_with, run_read};
use crate::unpack::{unpack, UnpackError};

pub(crate) use hooks::ReadHooks;

/// The only product id that is opened for the read.
pub const READ_PRODUCT_ID: u16 = 0x0A11;

/// The hint of an error at the enter step.
pub const PASSWORD_HINT: &str = "the radio may be protected by a password";
/// The hint of a lost connect answer at the open of the read.
pub const CABLE_HINT: &str = "disconnect the USB cable, connect it again and repeat the command";
/// The hint of a leave frame that the radio did not answer.
pub const OFF_ON_HINT: &str =
    "the radio may still be in its read mode: switch the radio off and on before the next session";

/// The offset and the size of the model string in the image header.
const MODEL_AT: usize = 0x3C;
const MODEL_LEN: usize = 28;
/// The offset of the module table position and the size of a table entry.
const TABLE_AT: usize = 0xC4;
const TABLE_ENTRY: usize = 5;

/// The model text of an unpacked image: the model string of the header, up to the first zero byte or all 28 bytes.
/// `None` for an image that is too short, a text that is empty or a text that is not printable ASCII.
pub(crate) fn image_model(image: &[u8]) -> Option<String> {
    let field = image.get(MODEL_AT..MODEL_AT + MODEL_LEN)?;
    let end = field.iter().position(|b| *b == 0).unwrap_or(field.len());
    let text = std::str::from_utf8(&field[..end]).ok()?;
    (!text.is_empty() && text.chars().all(|c| matches!(c, ' '..='~'))).then(|| text.to_string())
}

/// The identity of a packed stream, for the driver: the model of the unpacked image and the length of the stream. A
/// stream that does not unpack, or an image with no model text, gives none.
pub(crate) fn stream_identity(stream: &[u8]) -> Option<rigpack_proto::Identity> {
    let unpacked = unpack(stream).ok()?;
    Some(rigpack_proto::Identity {
        model: image_model(&unpacked.image)?,
        firmware: String::new(),
        size: stream.len(),
    })
}

/// What a caller decides for one read.
#[derive(Clone, Copy, Debug)]
pub struct ReadOptions<'a> {
    /// Read a model whose status is unverified or unknown (a model of a family that is not known is never read). Not
    /// stored: it holds for this run only.
    pub allow_untested_model: bool,
    /// The folder in which the kit's driver saves the packed stream and its sidecar. It must exist.
    pub backup_dir: &'a Path,
}

/// The result of a good read.
#[derive(Clone, PartialEq, Eq)]
pub struct CodeplugRead {
    /// The identity of the radio (model, family, status; the firmware is not known).
    pub identity: RadioIdentity,
    /// The bare image: the unpacked stream.
    pub image: Vec<u8>,
    /// The name of the layout of the image.
    pub layout: &'static str,
    /// The packed stream that the driver saved.
    pub stream_path: PathBuf,
    /// The sidecar of the packed stream.
    pub sidecar_path: PathBuf,
    /// Warnings for stderr (a stream length field that differs from the stream length).
    pub warnings: Vec<String>,
}

impl fmt::Debug for CodeplugRead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CodeplugRead")
            .field("identity", &self.identity)
            .field("image_len", &self.image.len())
            .field("layout", &self.layout)
            .finish()
    }
}

/// Why the packed stream is not a good image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageError {
    /// The stream does not unpack.
    Unpack(UnpackError),
    /// The header or the directory of the image does not pass the check.
    Directory(&'static str),
    /// The image length is not the module table position plus 5 bytes for each module.
    ModuleTable {
        /// The length of the image.
        image: usize,
        /// The length that the module table gives.
        expected: usize,
    },
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageError::Unpack(e) => write!(f, "the packed stream does not unpack: {e}"),
            ImageError::Directory(reason) => {
                write!(f, "the unpacked image fails the header check: {reason}")
            }
            ImageError::ModuleTable { image, expected } => write!(
                f,
                "the unpacked image has {image} bytes, the module table gives {expected}"
            ),
        }
    }
}

/// Why a read did not give an image.
#[derive(Debug)]
pub enum ReadError {
    /// The identify run failed.
    Identify(DriverError),
    /// The radio is not of the first family. Nothing more was sent.
    FamilyNotFirst {
        /// The model text of the radio.
        model: String,
        /// The family that the patterns decided.
        family: Family,
    },
    /// The model is unverified or unknown and the flag is not given.
    Untested {
        /// The model text of the radio.
        model: String,
        /// The status of the model.
        status: ModelStatus,
    },
    /// The hook of the caller refused the read before the read device was opened. Nothing more was sent.
    Refused(String),
    /// The read run failed.
    Read(DriverError),
    /// The read ended, but the stream is not a good image. The stream stays at `stream_path`.
    Image {
        /// Why.
        error: ImageError,
        /// The saved packed stream.
        stream_path: PathBuf,
        /// The sidecar of the packed stream.
        sidecar_path: PathBuf,
    },
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Identify(e) | ReadError::Read(e) => write!(f, "{e}"),
            ReadError::FamilyNotFirst { family, .. } => write!(
                f,
                "the radio is not of the first family (family: {}); nothing was read",
                family.name()
            ),
            ReadError::Untested { model, status } => write!(
                f,
                "the model {model} has the status {}; give --allow-untested-model to read it",
                status.name()
            ),
            ReadError::Refused(reason) => {
                write!(f, "the read was refused before it started: {reason}")
            }
            ReadError::Image { error, .. } => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ReadError {}

fn failure_of(error: &DriverError) -> Option<&rigpack_proto::Failure> {
    match error {
        DriverError::MachineFailed { failure, .. } => Some(failure),
        DriverError::Left { error, .. } => failure_of(error),
        _ => None,
    }
}

impl ReadError {
    /// The driver error of the run, when the run ended in the driver.
    pub fn driver_error(&self) -> Option<&DriverError> {
        match self {
            ReadError::Identify(e) | ReadError::Read(e) => Some(e),
            _ => None,
        }
    }

    /// The hints that the command adds to the error: the password at the enter step, the cable at a lost connect
    /// answer of the read, the off-and-on switch at a leave frame that the radio did not answer, and the reason of a
    /// stream that gives no identity.
    pub fn hints(&self) -> Vec<&'static str> {
        let ReadError::Read(error) = self else {
            return Vec::new();
        };
        let mut hints = Vec::new();
        if let Some(failure) = failure_of(error) {
            if failure.step == "leave" {
                hints.push(OFF_ON_HINT);
            }
            if failure.step == "enter" {
                hints.push(PASSWORD_HINT);
            }
            if failure.step == "connect" && failure.reason == rigpack_proto::Reason::Timeout {
                hints.push(CABLE_HINT);
            }
        }
        if error.leave().is_some_and(|l| l.name() == "unanswered") && !hints.contains(&OFF_ON_HINT)
        {
            hints.push(OFF_ON_HINT);
        }
        if matches!(
            error,
            DriverError::ImageUnknown | DriverError::BackupUnknown
        ) {
            hints.push("the packed stream did not unpack or has no model text");
        }
        hints
    }
}

/// The checks of a packed stream, after the driver returned: the unpack, the header and the directory, and the length
/// of the module table. A length field at offset 9 that differs from the stream length is a warning.
pub fn check_stream(stream: &[u8]) -> Result<(Vec<u8>, &'static str, Vec<String>), ImageError> {
    let unpacked = unpack(stream).map_err(ImageError::Unpack)?;
    let image = unpacked.image;
    let directory = read_directory(&image).map_err(|e| {
        ImageError::Directory(match e {
            DirectoryError::TooShort => "too_short",
            DirectoryError::NotAnImage => "not_an_image",
            DirectoryError::FormatNotSupported(_) => "format_not_supported",
        })
    })?;
    let table = directory.header.module_table_position as usize;
    let expected = table + TABLE_ENTRY * usize::from(directory.header.module_count);
    if image.len() != expected || image.len() < TABLE_AT + 4 {
        return Err(ImageError::ModuleTable {
            image: image.len(),
            expected,
        });
    }
    let layout = crate::layout::resolve(&directory).name();
    let mut warnings = Vec::new();
    if unpacked.stream_length_field as usize != stream.len() {
        warnings.push(format!(
            "warning: the stream length field is {}, the stream has {} bytes",
            unpacked.stream_length_field,
            stream.len()
        ));
    }
    Ok((image, layout, warnings))
}

/// Read the codeplug of the radio that `open` finds. `open` builds the kit's opener from the declaration it gets; it is
/// called twice: with the declaration of the pack for the identify run, and with the declaration narrowed to the
/// product id 0x0A11 for the read, so the pack's opener refuses any other product id before a frame is sent. The
/// `interrupt` handle, when there is one, is passed to both interruptible driver entries.
pub fn read_codeplug(
    open: &mut dyn FnMut(&UsbSettings) -> Box<dyn PacketOpener>,
    clock: &mut dyn Clock,
    interrupt: Option<&mut dyn Interrupt>,
    options: &ReadOptions<'_>,
) -> Result<CodeplugRead, ReadError> {
    read_codeplug_checked(open, clock, interrupt, options, &mut |_| Ok(()))
}

/// Like [`read_codeplug`], with a hook for the caller. The hook gets the identity, read-only, after the family and
/// status checks and before the read device is opened. It can only refuse: an `Err(reason)` ends the run with
/// [`ReadError::Refused`] and no read frame is sent. The hook sees no frame and cannot skip or reorder a check.
pub fn read_codeplug_checked(
    open: &mut dyn FnMut(&UsbSettings) -> Box<dyn PacketOpener>,
    clock: &mut dyn Clock,
    mut interrupt: Option<&mut dyn Interrupt>,
    options: &ReadOptions<'_>,
    before_read: &mut dyn FnMut(&RadioIdentity) -> Result<(), String>,
) -> Result<CodeplugRead, ReadError> {
    let mut identify_opener = open(crate::usb_settings());
    let found = run_identify_with(
        &mut *identify_opener,
        clock,
        interrupt.as_mut().map(|h| &mut **h as &mut dyn Interrupt),
    )
    .map_err(ReadError::Identify)?;
    drop(identify_opener);
    let identity = describe(&found);
    if identity.family != Family::First {
        return Err(ReadError::FamilyNotFirst {
            model: identity.model,
            family: identity.family,
        });
    }
    if identity.model_status != ModelStatus::Verified && !options.allow_untested_model {
        return Err(ReadError::Untested {
            model: identity.model,
            status: identity.model_status,
        });
    }
    before_read(&identity).map_err(ReadError::Refused)?;
    let narrowed = crate::usb_settings()
        .for_product(READ_PRODUCT_ID)
        .expect("the declaration has a row for the product id of the read");
    let mut read_opener = open(&narrowed);
    let done = run_read(
        &mut *read_opener,
        clock,
        interrupt.as_mut().map(|h| &mut **h as &mut dyn Interrupt),
        &found,
        options.backup_dir,
    )
    .map_err(ReadError::Read)?;
    match check_stream(&done.image) {
        Ok((image, layout, warnings)) => Ok(CodeplugRead {
            identity,
            image,
            layout,
            stream_path: done.backup,
            sidecar_path: done.sidecar,
            warnings,
        }),
        Err(error) => Err(ReadError::Image {
            error,
            stream_path: done.backup,
            sidecar_path: done.sidecar,
        }),
    }
}
