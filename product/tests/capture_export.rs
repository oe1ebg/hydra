//! Test of the built-in `capture export` of the kit in the hydra program (capability product-cli, H13.3): a file that
//! is not a capture never shows in any output. Every device is a counter: no test opens a device.

use std::cell::Cell;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hydra_cli::PRODUCT;
use hydra_pack::usb_settings;
use rigpack_cli::{mcp_with, run_with, RadioIo};
use rigpack_io::usb::fake::FakeUsb;
use rigpack_io::{Clock, PacketOpener};
use serde_json::{json, Value};

/// The pattern that is planted in the files. It must show in no output.
const PATTERN: &str = "PLANTED-5c1e9a7b";

struct NoWait;

impl Clock for NoWait {
    fn sleep(&mut self, _ms: u64) {}
}

/// A folder in the temporary directory, removed at the end.
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let path = std::env::temp_dir().join(format!("hydra-capexp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Dir(path)
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Files that are not captures, each with the pattern in it.
fn files(dir: &Dir) -> Vec<PathBuf> {
    let mut image = vec![0u8; 64];
    image.extend_from_slice(PATTERN.as_bytes());
    image.extend_from_slice(&[0xFF, 0x00, 0x80]);
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("image.bin", image),
        (
            "text.txt",
            format!("line one\n{PATTERN}\nline three\n").into_bytes(),
        ),
        (
            "json.json",
            format!("{{\"events\": \"{PATTERN}\", \"{PATTERN}\": 1}}").into_bytes(),
        ),
        (
            "json-cut.json",
            format!("{{\"kind\": \"{PATTERN}").into_bytes(),
        ),
        ("pcapng-like.pcapng", {
            let mut b = vec![0x0A, 0x0D, 0x0D, 0x0A, 0x1C, 0, 0, 0];
            b.extend_from_slice(PATTERN.as_bytes());
            b
        }),
    ];
    cases
        .into_iter()
        .map(|(name, bytes)| {
            let path = dir.path(name);
            std::fs::write(&path, bytes).unwrap();
            path
        })
        .collect()
}

/// An IO whose every opener counts and then fails the test.
fn counting_io(opens: &Rc<Cell<usize>>) -> RadioIo {
    let mut io = RadioIo::system();
    let counter = opens.clone();
    io.packet = Some(Box::new(move |_| {
        counter.set(counter.get() + 1);
        Box::new(FakeUsb::new().opener(usb_settings().clone(), Box::new(NoWait)))
            as Box<dyn PacketOpener>
    }));
    let counter = opens.clone();
    io.stream = Box::new(move |_, _, _| {
        counter.set(counter.get() + 1);
        panic!("a serial line was opened")
    });
    io
}

fn tree_text(dir: &Path) -> Vec<u8> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all.extend(tree_text(&path));
        } else if path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("out"))
        {
            all.extend(std::fs::read(path).unwrap());
        }
    }
    all
}

fn has_pattern(bytes: &[u8]) -> bool {
    bytes
        .windows(PATTERN.len())
        .any(|w| w == PATTERN.as_bytes())
}

// H13.3
#[test]
fn a_file_that_is_not_a_capture_is_in_no_output_of_capture_export() {
    let dir = Dir::new("cli");
    let opens = Rc::new(Cell::new(0usize));
    for file in files(&dir) {
        for json in [false, true] {
            let output = dir.path("out.pcapng");
            let mut args = vec!["hydra".to_owned()];
            if json {
                args.push("--json".to_owned());
            }
            args.extend([
                "capture".to_owned(),
                "export".to_owned(),
                file.to_string_lossy().into_owned(),
                "--out".to_owned(),
                output.to_string_lossy().into_owned(),
            ]);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let mut io = counting_io(&opens);
            let code = run_with(&PRODUCT, &args, &mut io, &mut out, &mut err);
            let label = format!(
                "{} json={json}",
                file.file_name().unwrap().to_string_lossy()
            );
            assert_ne!(code, 0, "{label}");
            assert!(!has_pattern(&out), "{label}: the pattern is in stdout");
            assert!(!has_pattern(&err), "{label}: the pattern is in stderr");
            assert!(
                !has_pattern(&std::fs::read(&output).unwrap_or_default()),
                "{label}: the pattern is in the output file"
            );
            assert!(
                !has_pattern(&tree_text(&dir.0)),
                "{label}: the pattern is in a written file"
            );
            let _ = std::fs::remove_file(&output);
        }
    }
    assert_eq!(opens.get(), 0, "a device was opened");
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Shared {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct ChanRead {
    rx: Receiver<Vec<u8>>,
    cur: Vec<u8>,
    pos: usize,
}

impl Read for ChanRead {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.cur.len() {
            match self.rx.recv() {
                Ok(chunk) => {
                    self.cur = chunk;
                    self.pos = 0;
                }
                Err(_) => return Ok(0),
            }
        }
        let n = buf.len().min(self.cur.len() - self.pos);
        buf[..n].copy_from_slice(&self.cur[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

// H13.3
#[test]
fn a_file_that_is_not_a_capture_is_in_no_answer_of_the_mcp_tool() {
    let dir = Dir::new("mcp");
    let calls: Vec<(PathBuf, PathBuf)> = files(&dir)
        .into_iter()
        .enumerate()
        .map(|(i, f)| (f, dir.path(&format!("out{i}.pcapng"))))
        .collect();
    let (tx, rx) = channel::<Vec<u8>>();
    let shared = Shared::default();
    let client_out = shared.clone();
    let client_calls = calls.clone();
    let client = std::thread::spawn(move || {
        let mut seen = 0usize;
        let mut id = 0u64;
        let mut request = |method: &str, params: Value| -> Value {
            id += 1;
            let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
            tx.send([line.to_string().into_bytes(), b"\n".to_vec()].concat())
                .unwrap();
            let end = Instant::now() + Duration::from_secs(30);
            loop {
                let text = String::from_utf8(client_out.0.lock().unwrap().clone()).unwrap();
                for l in text.lines().skip(seen) {
                    seen += 1;
                    let v: Value = serde_json::from_str(l).unwrap();
                    if v["id"] == id {
                        return v;
                    }
                }
                assert!(Instant::now() < end, "no answer to {method}");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {},
                   "clientInfo": {"name": "t", "version": "0"}}),
        );
        let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        tx.send([note.to_string().into_bytes(), b"\n".to_vec()].concat())
            .unwrap();
        let mut answers = Vec::new();
        for (file, output) in &client_calls {
            answers.push(request(
                "tools/call",
                json!({"name": "capture_export", "arguments": {
                    "path": file.to_string_lossy(), "output": output.to_string_lossy()}}),
            ));
        }
        drop(tx);
        answers
    });
    let opens = Rc::new(Cell::new(0usize));
    let mut io = counting_io(&opens);
    let code = mcp_with(
        &PRODUCT,
        &["hydra".to_owned(), "mcp".to_owned()],
        &mut io,
        Box::new(ChanRead {
            rx,
            cur: Vec::new(),
            pos: 0,
        }),
        Box::new(shared),
        &mut Vec::new(),
    );
    let answers = client.join().unwrap();
    assert_eq!(code, 0);
    assert_eq!(answers.len(), calls.len());
    for (answer, (file, _)) in answers.iter().zip(&calls) {
        let label = file.file_name().unwrap().to_string_lossy().into_owned();
        let text = answer.to_string();
        assert!(
            !text.contains(PATTERN),
            "{label}: the pattern is in the answer"
        );
        let failed = answer.get("error").is_some() || answer["result"]["isError"] == true;
        assert!(failed, "{label}: the call did not fail: {text}");
    }
    assert!(
        !has_pattern(&tree_text(&dir.0)),
        "the pattern is in a written file"
    );
    assert_eq!(opens.get(), 0, "a device was opened");
}
