//! The command `radio-read OUT` (capability `codeplug-read`): read the codeplug of the connected first-family radio and
//! write the bare image to OUT.
//!
//! The command checks OUT before it opens a device, and never overwrites a file. The kit's driver saves the packed
//! stream and its sidecar in a backup folder: by default a new private folder in the system temporary folder, removed
//! at every end of the run; with `--keep-packed` the product's normal backup folder, and both files stay. The image is
//! written with mode 0600 on Unix. The files can hold passwords, keys and the serial number, so the output says so, and
//! it shows no serial number, no content and no hash of a content. The command is not offered over MCP.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use rigpack_cli::{ArgSpec, Call, CommandSpec, Extension, RadioIo};
use rigpack_io::backup_dir::{default_backup_dir, Os};
use rigpack_io::report::{error_json, exit_of_code};
use rigpack_io::PacketOpener;
use serde_json::{json, Value};

use hydra_pack::read::{read_codeplug, CodeplugRead, ReadError, ReadOptions, UsbSettings};

/// The notice about the content of the files.
pub const NOTICE: &str = "the image and the packed stream can hold passwords, keys and the serial number: keep them private";

static ARGS: [ArgSpec; 3] = [
    ArgSpec::positional(
        "out",
        rigpack_cli::ValueType::Path,
        "The file for the bare image; it must not exist",
    ),
    ArgSpec::flag(
        "allow-untested-model",
        "Read a model whose status is unverified or unknown (this run only; a family that is not known is refused)",
    ),
    ArgSpec::flag(
        "keep-packed",
        "Keep the packed stream and its sidecar in the backup folder of the product",
    ),
];

static SPEC: CommandSpec = CommandSpec {
    name: "radio-read",
    help: "Read the codeplug of the connected radio of the first family and write the bare image to OUT (read-only; Ctrl-C waits for the radio and then ends the run)",
    args: &ARGS,
    rest: false,
};

/// The subcommand `radio-read`.
pub struct RadioRead;

/// A private folder for the packed stream, removed when the guard is dropped.
struct Private {
    dir: PathBuf,
    remove: bool,
}

impl Private {
    fn warn_on_failure(self, err: &mut dyn std::io::Write) {
        if self.remove {
            if let Err(e) = std::fs::remove_dir_all(&self.dir) {
                let _ = writeln!(
                    err,
                    "warning: the private folder {} could not be removed ({}); it can hold the packed stream",
                    self.dir.display(),
                    e.kind()
                );
            }
        }
    }
}

#[cfg(unix)]
fn create_private(dir: &Path, recursive: bool) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(recursive)
        .mode(0o700)
        .create(dir)
}

#[cfg(not(unix))]
fn create_private(dir: &Path, recursive: bool) -> std::io::Result<()> {
    if recursive {
        std::fs::create_dir_all(dir)
    } else {
        std::fs::create_dir(dir)
    }
}

/// A new private folder in the system temporary folder.
fn temp_folder() -> std::io::Result<PathBuf> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("hydra-read-{}-{nanos}-{n}", std::process::id()));
    create_private(&dir, false)?;
    Ok(dir)
}

/// The product's normal kit backup folder, ready for a file.
fn kept_folder(io_base: &mut dyn FnMut() -> Result<PathBuf, String>) -> Result<PathBuf, String> {
    let base = io_base()?;
    let base = base
        .to_str()
        .ok_or_else(|| "the data folder of the user is not valid text".to_string())?;
    let dir = PathBuf::from(default_backup_dir(Os::current(), "hydra", base)?);
    if dir.exists() && !dir.is_dir() {
        return Err(format!(
            "the backup folder {} is not a folder",
            dir.display()
        ));
    }
    if !dir.is_dir() {
        create_private(&dir, true).map_err(|e| {
            format!(
                "the backup folder {} cannot be created ({})",
                dir.display(),
                e.kind()
            )
        })?;
    }
    rigpack_io::probe_backup_dir(&dir).map_err(|e| {
        format!(
            "the backup folder {} does not accept files ({e})",
            dir.display()
        )
    })?;
    Ok(dir)
}

#[cfg(unix)]
fn open_new(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
fn open_new(path: &Path) -> std::io::Result<std::fs::File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

/// Write `image` to a new file at `path`. A file that exists is never overwritten. After a failed write, the partial
/// file that this call created is removed.
fn write_new(path: &Path, image: &[u8]) -> std::io::Result<()> {
    let mut file = open_new(path)?;
    let written = file.write_all(image).and_then(|()| file.sync_all());
    if written.is_err() {
        drop(file);
        let _ = std::fs::remove_file(path);
    }
    written
}

fn report_text(done: &CodeplugRead, out: &Path, packed: Option<&Path>) -> String {
    let identity = &done.identity;
    let mut text = format!(
        "model: {}\nfirmware: {}\nfamily: {}\nmodel status: {}\nimage size: {}\nlayout: {}\nimage file: {}\n",
        identity.model,
        identity.firmware.as_deref().unwrap_or("not known"),
        identity.family.name(),
        identity.model_status.name(),
        done.image.len(),
        done.layout,
        out.display(),
    );
    if let Some(packed) = packed {
        text.push_str(&format!("packed stream: {}\n", packed.display()));
    }
    text.push_str(&format!("note: {NOTICE}\n"));
    text
}

fn report_json(done: &CodeplugRead, out: &Path, packed: Option<&Path>) -> Value {
    let identity = &done.identity;
    let mut v = json!({
        "model": identity.model,
        "firmware": identity.firmware,
        "family": identity.family.name(),
        "model_status": identity.model_status.name(),
        "image_size": done.image.len(),
        "layout": done.layout,
        "image_file": out.display().to_string(),
    });
    if let (Some(packed), Some(o)) = (packed, v.as_object_mut()) {
        o.insert(
            "packed_stream".to_string(),
            json!(packed.display().to_string()),
        );
    }
    v
}

/// Report an error that is not a driver error: the code, the message and the hints.
fn refused(call: &mut Call, code: &str, message: &str, hints: &[&str], exit: u8) -> u8 {
    if call.json {
        let mut v = json!({"code": code, "message": message});
        if !hints.is_empty() {
            v["hints"] = json!(hints);
        }
        let _ = writeln!(call.out, "{v}");
    } else {
        let _ = writeln!(call.err, "error: {message}");
        for hint in hints {
            let _ = writeln!(call.err, "hint: {hint}");
        }
    }
    exit
}

fn read_failed(call: &mut Call, error: &ReadError, keep: bool) -> u8 {
    let hints = error.hints();
    if let Some(driver) = error.driver_error() {
        if call.json {
            let mut v = error_json(driver);
            if !hints.is_empty() {
                v["hints"] = json!(hints);
            }
            let _ = writeln!(call.out, "{v}");
        } else {
            let _ = writeln!(call.err, "error: {error}");
            for hint in &hints {
                let _ = writeln!(call.err, "hint: {hint}");
            }
        }
        return exit_of_code(driver.code());
    }
    let (code, exit) = match error {
        ReadError::FamilyNotFirst { .. } => ("family-not-first", 4),
        ReadError::Untested { .. } => ("model-untested", 4),
        _ => ("image-invalid", 1),
    };
    let mut message = error.to_string();
    if let (true, ReadError::Image { stream_path, .. }) = (keep, error) {
        message.push_str(&format!(
            "; the packed stream stays at {}",
            stream_path.display()
        ));
    }
    refused(call, code, &message, &hints, exit)
}

impl Extension for RadioRead {
    fn command(&self) -> &CommandSpec {
        &SPEC
    }

    fn run(&self, call: &mut Call) -> u8 {
        refused(
            call,
            "no-radio",
            "radio-read needs the radio transport of the program",
            &[],
            1,
        )
    }

    fn opens_radio(&self) -> bool {
        true
    }

    fn run_radio(&self, call: &mut Call, io: &mut RadioIo) -> u8 {
        let Some(out) = call.values.one("out").map(PathBuf::from) else {
            return refused(call, "usage", "OUT is missing", &[], 2);
        };
        let (allow, keep) = (
            call.values.flag("allow-untested-model"),
            call.values.flag("keep-packed"),
        );
        // OUT is checked before a device is opened, and a file that exists is never overwritten.
        if std::fs::symlink_metadata(&out).is_ok() {
            let message = format!("{} exists; it is not overwritten", out.display());
            return refused(call, "out-exists", &message, &[], 1);
        }
        let RadioIo {
            packet,
            clock,
            interrupt,
            data_base,
            ..
        } = io;
        let Some(maker) = packet.as_mut() else {
            return refused(call, "no-usb", "this build has no USB transport", &[], 1);
        };
        let private = if keep {
            match kept_folder(data_base) {
                Ok(dir) => Private { dir, remove: false },
                Err(message) => return refused(call, "backup-dir-missing", &message, &[], 1),
            }
        } else {
            match temp_folder() {
                Ok(dir) => Private { dir, remove: true },
                Err(e) => {
                    let message = format!("a private folder cannot be created ({})", e.kind());
                    return refused(call, "backup-dir-missing", &message, &[], 1);
                }
            }
        };
        let _ = writeln!(call.err, "reading the radio: identify, then the codeplug");
        let mut open = |settings: &UsbSettings| -> Box<dyn PacketOpener> { maker(settings) };
        let result = read_codeplug(
            &mut open,
            &mut **clock,
            interrupt
                .as_mut()
                .map(|h| &mut **h as &mut dyn rigpack_io::Interrupt),
            &ReadOptions {
                allow_untested_model: allow,
                backup_dir: &private.dir,
            },
        );
        let code = match result {
            Err(error) => read_failed(call, &error, keep),
            Ok(done) => {
                for warning in &done.warnings {
                    let _ = writeln!(call.err, "{warning}");
                }
                let packed = keep.then_some(done.stream_path.as_path());
                match write_new(&out, &done.image) {
                    Err(e) => {
                        let mut message = format!(
                            "the image cannot be written to {} ({})",
                            out.display(),
                            e.kind()
                        );
                        if let Some(packed) = packed {
                            message.push_str(&format!(
                                "; the packed stream stays at {}",
                                packed.display()
                            ));
                        }
                        refused(call, "out-write", &message, &[], 1)
                    }
                    Ok(()) => {
                        if call.json {
                            let _ = writeln!(call.out, "{}", report_json(&done, &out, packed));
                            let _ = writeln!(call.err, "note: {NOTICE}");
                        } else {
                            let _ = call
                                .out
                                .write_all(report_text(&done, &out, packed).as_bytes());
                        }
                        rigpack_cli::OK
                    }
                }
            }
        };
        private.warn_on_failure(call.err);
        code
    }
}
