//! The command `radio-read OUT` (capability `codeplug-read`): read the codeplug of the connected first-family radio and
//! write the bare image to OUT.
//!
//! The command checks OUT before it opens a device, and never overwrites a file. The kit's driver saves the packed
//! stream and its sidecar in a backup folder: by default a new private folder in the system temporary folder, removed
//! at every end of the run; with `--keep-packed` the product's normal backup folder, and both files stay. The image is
//! written with mode 0600 on Unix. The files can hold passwords, keys and the serial number, so the output says so, and
//! it shows no serial number, no content and no hash of a content. The command is not offered over MCP.

use std::fs::OpenOptions;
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

/// The folder in which the driver saves the packed stream. The type has no `Drop` code: the explicit call of
/// [`Private::finish`] at the end of the run removes a private folder, and a failed removal gives a warning.
struct Private {
    dir: PathBuf,
    remove: bool,
}

impl Private {
    fn finish(self, err: &mut dyn std::io::Write) {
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
///
/// The second value is a warning for a folder that existed before and that other users can read: the kit writes the
/// kept files with its default mode, and the command sets mode 0600 only after the driver returns.
fn kept_folder(
    io_base: &mut dyn FnMut() -> Result<PathBuf, String>,
) -> Result<(PathBuf, Option<String>), String> {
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
    let existed = dir.is_dir();
    if !existed {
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
    let warning = (existed && others_can_read(&dir)).then(|| {
        format!(
            "warning: the backup folder {} can be read by other users; the kept files are private only after the read ends",
            dir.display()
        )
    });
    Ok((dir, warning))
}

/// Whether the group or other users have the read permission of `dir` (Unix only).
#[cfg(unix)]
fn others_can_read(dir: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(dir).is_ok_and(|m| m.permissions().mode() & 0o044 != 0)
}

#[cfg(not(unix))]
fn others_can_read(_dir: &Path) -> bool {
    false
}

/// Give mode 0600 to a kept file (Unix only).
#[cfg(unix)]
fn restrict(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn restrict(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Give mode 0600 to the kept stream and its sidecar after the driver returned. A file whose mode cannot be set gets
/// a warning that names it.
fn restrict_kept(files: [&Path; 2], err: &mut dyn std::io::Write) {
    for file in files {
        if let Err(e) = restrict(file) {
            let _ = writeln!(
                err,
                "warning: the mode of {} could not be set to 0600 ({}); other users may be able to read it",
                file.display(),
                e.kind()
            );
        }
    }
}

/// Check, before a device is opened, that the folder of OUT exists, is a folder and can take a new file. The check
/// uses the kit's probe, which makes one file and removes it again, so the folder holds no new entry afterwards.
fn check_parent(out: &Path) -> Result<(), String> {
    let parent = match out.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    match std::fs::metadata(parent) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(format!(
            "the folder {} for the image file does not exist",
            parent.display()
        )),
        Err(e) => Err(format!(
            "the folder {} for the image file cannot be read ({})",
            parent.display(),
            e.kind()
        )),
        Ok(m) if !m.is_dir() => Err(format!(
            "{} is not a folder, so the image file cannot be made in it",
            parent.display()
        )),
        Ok(_) => rigpack_io::probe_backup_dir(parent).map_err(|_| {
            format!(
                "the folder {} cannot take a new file for the image",
                parent.display()
            )
        }),
    }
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

/// Why a write of OUT failed, and whether an incomplete file of this run stays at OUT.
struct WriteFailure {
    kind: std::io::ErrorKind,
    partial_stays: bool,
}

/// Write `image` to a new file at `path` through the sink that `wrap` makes of the open file. A file that exists is
/// never overwritten. After a failed write, `remove` takes away the partial file that this call created; a file that
/// this call did not create is never removed.
fn write_new_with<W: std::io::Write>(
    path: &Path,
    image: &[u8],
    wrap: impl FnOnce(std::fs::File) -> W,
    remove: &dyn Fn(&Path) -> std::io::Result<()>,
) -> Result<(), WriteFailure> {
    let file = open_new(path).map_err(|e| WriteFailure {
        kind: e.kind(),
        partial_stays: false,
    })?;
    let written = (move || -> std::io::Result<()> {
        let sync = file.try_clone()?;
        let mut sink = wrap(file);
        sink.write_all(image)?;
        sink.flush()?;
        drop(sink);
        sync.sync_all()
    })();
    match written {
        Ok(()) => Ok(()),
        Err(e) => Err(WriteFailure {
            kind: e.kind(),
            partial_stays: remove(path).is_err_and(|r| r.kind() != std::io::ErrorKind::NotFound),
        }),
    }
}

/// Write `image` to a new file at `path` (see [`write_new_with`]).
fn write_new(path: &Path, image: &[u8]) -> Result<(), WriteFailure> {
    write_new_with(path, image, |file| file, &|p| std::fs::remove_file(p))
}

/// The error text of a failed write of OUT. It names the kept stream only when `packed` is given.
fn write_failed_message(out: &Path, failure: &WriteFailure, packed: Option<&Path>) -> String {
    let mut message = format!(
        "the image cannot be written to {} ({})",
        out.display(),
        failure.kind
    );
    if failure.partial_stays {
        message.push_str(&format!(
            "; an incomplete file that can hold keys stays at {}",
            out.display()
        ));
    }
    if let Some(packed) = packed {
        message.push_str(&format!(
            "; the packed stream stays at {}",
            packed.display()
        ));
    }
    message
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
        if let Err(message) = check_parent(&out) {
            return refused(call, "out-folder", &message, &[], 1);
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
                Ok((dir, warning)) => {
                    if let Some(warning) = warning {
                        let _ = writeln!(call.err, "{warning}");
                    }
                    Private { dir, remove: false }
                }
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
            Err(error) => {
                // The kit wrote the kept files with its default mode: the command restricts them now.
                if let (
                    true,
                    ReadError::Image {
                        stream_path,
                        sidecar_path,
                        ..
                    },
                ) = (keep, &error)
                {
                    restrict_kept([stream_path, sidecar_path], call.err);
                }
                read_failed(call, &error, keep)
            }
            Ok(done) => {
                if keep {
                    restrict_kept([&done.stream_path, &done.sidecar_path], call.err);
                }
                for warning in &done.warnings {
                    let _ = writeln!(call.err, "{warning}");
                }
                let packed = keep.then_some(done.stream_path.as_path());
                match write_new(&out, &done.image) {
                    Err(failure) => {
                        let message = write_failed_message(&out, &failure, packed);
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
        private.finish(call.err);
        code
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sink that takes `left` bytes and then fails, as a full disk does.
    struct FailAfter {
        file: std::fs::File,
        left: usize,
    }

    impl std::io::Write for FailAfter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            if self.left == 0 {
                return Err(std::io::Error::other("no space"));
            }
            let n = buf.len().min(self.left);
            self.left -= n;
            self.file.write(&buf[..n])
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.file.flush()
        }
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("hydra-unit-write-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // REQ-10
    #[test]
    fn a_write_that_fails_after_some_bytes_leaves_no_file_at_out() {
        let dir = scratch("partial");
        let out = dir.join("image.out");
        let failure = write_new_with(&out, &[7; 64], |file| FailAfter { file, left: 10 }, &|p| {
            std::fs::remove_file(p)
        })
        .expect_err("the write fails");
        assert!(!failure.partial_stays);
        assert!(!out.exists(), "the partial file is removed");
        let _ = std::fs::remove_dir_all(dir);
    }

    // REQ-8
    #[test]
    fn a_partial_file_that_cannot_be_removed_is_named_in_the_error() {
        let dir = scratch("stays");
        let out = dir.join("image.out");
        let failure = write_new_with(&out, &[7; 64], |file| FailAfter { file, left: 10 }, &|_| {
            Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
        })
        .expect_err("the write fails");
        assert!(failure.partial_stays);
        assert!(out.exists(), "the removal failed, so the file stays");
        let message = write_failed_message(&out, &failure, None);
        assert!(message.contains(&out.display().to_string()), "{message}");
        assert!(
            message.contains("an incomplete file that can hold keys stays"),
            "{message}"
        );
        // with a working removal the text is absent
        let _ = std::fs::remove_file(&out);
        let failure = write_new_with(&out, &[7; 64], |file| FailAfter { file, left: 10 }, &|p| {
            std::fs::remove_file(p)
        })
        .expect_err("the write fails");
        assert!(!write_failed_message(&out, &failure, None).contains("incomplete file"));
        let _ = std::fs::remove_dir_all(dir);
    }

    // REQ-12
    #[test]
    fn a_file_that_exists_at_out_is_not_touched_by_the_write() {
        let dir = scratch("exists");
        let out = dir.join("image.out");
        std::fs::write(&out, b"keep me").unwrap();
        let failure = write_new(&out, b"new").expect_err("the open fails");
        assert_eq!(failure.kind, std::io::ErrorKind::AlreadyExists);
        assert!(!failure.partial_stays);
        assert_eq!(std::fs::read(&out).unwrap(), b"keep me");
        let _ = std::fs::remove_dir_all(dir);
    }

    // REQ-7
    #[test]
    fn a_relative_out_with_no_folder_part_uses_the_current_folder() {
        let before: Vec<_> = std::fs::read_dir(".")
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert!(check_parent(Path::new("image.out")).is_ok());
        let after: Vec<_> = std::fs::read_dir(".")
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(before.len(), after.len());
    }
}
