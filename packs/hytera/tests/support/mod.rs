//! Synthetic test support for the frame protocol and the read gate: the transcript loader and a fake radio.
//!
//! Nothing here does I/O except reading the tracked transcript file. The checksums are computed here again, on
//! purpose and apart from the pack, so a test does not trust the code under test. No capture and no real radio
//! data is used.
#![allow(dead_code)]

use std::collections::VecDeque;

pub const HOST: u8 = 0x20;
pub const RADIO: u8 = 0x10;

/// One line of `conformance/frames/transcripts.txt`.
pub struct Line {
    pub kind: String,
    pub name: String,
    pub check: String,
    pub bytes: Vec<u8>,
}

pub fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

pub fn transcripts() -> Vec<Line> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/frames/transcripts.txt");
    std::fs::read_to_string(path)
        .expect("the tracked transcripts exist")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            assert_eq!(f.len(), 4, "{l}");
            Line {
                kind: f[0].into(),
                name: f[1].into(),
                check: f[2].into(),
                bytes: unhex(f[3]),
            }
        })
        .collect()
}

pub fn transcript(kind: &str, name: &str) -> Vec<u8> {
    transcripts()
        .into_iter()
        .find(|l| l.kind == kind && l.name == name)
        .unwrap_or_else(|| panic!("no transcript {kind} {name}"))
        .bytes
}

pub fn outer_sum(packet: &[u8]) -> u16 {
    let mut data = packet.to_vec();
    data[10] = 0;
    data[11] = 0;
    let mut total: u32 = 0;
    for pair in data.chunks(2) {
        total += u32::from(pair[0]) | pair.get(1).map_or(0, |b| u32::from(*b) << 8);
    }
    while total >> 16 != 0 {
        total = (total & 0xFFFF) + (total >> 16);
    }
    !(total as u16)
}

pub fn inner_sum(opcode: u16, payload: &[u8]) -> u8 {
    let mut sum = 0u8;
    for b in opcode
        .to_le_bytes()
        .into_iter()
        .chain((payload.len() as u16).to_le_bytes())
        .chain(payload.iter().copied())
    {
        sum = sum.wrapping_add(b);
    }
    (!sum).wrapping_add(0x33)
}

pub fn inner(opcode: u16, payload: &[u8]) -> Vec<u8> {
    let mut f = vec![0x02];
    f.extend(opcode.to_le_bytes());
    f.extend((payload.len() as u16).to_le_bytes());
    f.extend(payload);
    f.push(inner_sum(opcode, payload));
    f.push(0x03);
    f
}

/// Wrap `inner` into an outer packet with correct length and checksum.
pub fn outer(version: u8, opcode: u8, src: u8, dst: u8, number: u16, inner: &[u8]) -> Vec<u8> {
    let mut p = vec![0x7E, version, 0, opcode, src, dst];
    p.extend(number.to_be_bytes());
    p.extend(((12 + inner.len()) as u16).to_be_bytes());
    p.extend([0, 0]);
    p.extend(inner);
    refresh(&mut p);
    p
}

/// Set the outer length and checksum of a packet after a change.
pub fn refresh(p: &mut [u8]) {
    let n = p.len() as u16;
    p[8..10].copy_from_slice(&n.to_be_bytes());
    let c = outer_sum(p);
    p[10..12].copy_from_slice(&c.to_le_bytes());
}

pub fn answer(opcode: u16, payload: &[u8], number: u16) -> Vec<u8> {
    outer(4, 0, RADIO, HOST, number, &inner(opcode | 0x8000, payload))
}

pub fn request(opcode: u16, payload: &[u8]) -> Vec<u8> {
    outer(1, 0, HOST, RADIO, 0, &inner(opcode, payload))
}

pub fn block_request(address: u32, length: u16) -> Vec<u8> {
    let mut p = vec![0, 0, 0, 1, 0, 0];
    p.extend(address.to_le_bytes());
    p.extend(length.to_le_bytes());
    request(0x01C7, &p)
}

pub fn connect_request() -> Vec<u8> {
    outer(0, 0xFE, HOST, RADIO, 0, &[])
}

/// The opcode of a request packet (inner opcode), or 0xFE for the connect request.
pub fn opcode_of(request: &[u8]) -> u16 {
    if request.len() == 12 {
        0xFE
    } else {
        u16::from_le_bytes([request[13], request[14]])
    }
}

/// The failure that the fake radio shows at one opcode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fail {
    None,
    Silent,
    /// The answer comes once the next request is sent.
    Late,
    WrongNumber(u16),
    WrongOpcode,
    OuterChecksum,
    InnerChecksum,
    Cut,
    TooLong,
    Status(u8),
    StatusShort(u8),
    NotSupported,
    TwoTransfers,
    ZeroTransfer,
    ExtraBytes,
    /// Answers the leave request after a late block answer.
    LateBeforeLeave,
    /// The enter answer is lost: no answer and no later leave answer is needed.
    LostEnter,
    /// Block answers fail with a number gap: the first answers are lost, the next one has a gap.
    RetryGap,
    Disconnect,
}

/// A radio without I/O. `respond` takes one request and gives the IN transfers that the radio would send.
pub struct FakeRadio {
    pub fail_at: Option<u16>,
    pub mode: Fail,
    pub sent: Vec<Vec<u8>>,
    pub counter: u16,
    pub stream: Vec<u8>,
    pub late: VecDeque<Vec<u8>>,
    pub disconnected: bool,
    /// The model text of the model answer (synthetic), as UTF-16 code units.
    pub model_units: Vec<u16>,
    /// The text of every string answer (synthetic), as UTF-16 code units.
    pub string_units: Vec<u16>,
    /// Put the planted markers into every private value of the identity answers.
    pub plant: bool,
    /// The image size that the prepare answer announces.
    pub image_size: u32,
    blocks_failed: u8,
}

/// The synthetic model text of a good fake radio.
pub const MODEL: &str = "TEST-100-X";

/// The markers that a planted fake radio puts into the private values of its identity answers: the identity block,
/// the bytes of the model answer outside the model text, and the string answers.
pub const MARKER_BLOCK: &[u8] = b"PLANT-BLOCK-VALUE-0123456789-ABC";
pub const MARKER_MODEL_HEAD: &[u8] = b"PLM-HEA";
pub const MARKER_MODEL_TAIL: &[u8] = b"PLANT-MODEL-TAIL-ZZZ";
pub const MARKER_STRING_HEAD: &[u8] = b"PLS";
pub const MARKER_STRING_BODY: &[u8] = b"PLANT-STRING-BODY-VALUE-QQQ-0123456789-0123456789";

pub fn markers() -> Vec<&'static [u8]> {
    vec![
        MARKER_BLOCK,
        MARKER_MODEL_HEAD,
        MARKER_MODEL_TAIL,
        MARKER_STRING_HEAD,
        MARKER_STRING_BODY,
    ]
}

/// The 72-byte payload of a model answer: status 00, the head bytes, 00 padding, the text as UTF-16LE from offset 8.
fn model_payload(units: &[u16], plant: bool) -> Vec<u8> {
    let mut p = vec![0u8; 72];
    let mut at = 8;
    for unit in units {
        p[at..at + 2].copy_from_slice(&unit.to_le_bytes());
        at += 2;
    }
    if plant {
        p[1..8].copy_from_slice(MARKER_MODEL_HEAD);
        let tail_at = at + 2;
        p[tail_at..tail_at + MARKER_MODEL_TAIL.len()].copy_from_slice(MARKER_MODEL_TAIL);
    }
    p
}

pub const STREAM_LENGTH: u32 = 3000;

impl FakeRadio {
    pub fn good() -> Self {
        Self::failing(0, Fail::None)
    }

    /// A good radio that answers the model query with `text`.
    pub fn with_model(text: &str) -> Self {
        let mut radio = Self::good();
        radio.model_units = text.encode_utf16().collect();
        radio
    }

    /// A good radio that answers the model query with `text` and serves `stream`. The prepare answer announces the
    /// stream length and the unpacked size of the stream header.
    pub fn with_stream(text: &str, stream: Vec<u8>) -> Self {
        let mut radio = Self::with_model(text);
        radio.image_size = u32::from_le_bytes([stream[5], stream[6], stream[7], stream[8]]);
        radio.stream = stream;
        radio
    }

    /// A good radio whose private values hold the planted markers.
    pub fn planted() -> Self {
        let mut radio = Self::good();
        radio.plant = true;
        radio
    }

    pub fn failing(opcode: u16, mode: Fail) -> Self {
        FakeRadio {
            fail_at: Some(opcode),
            mode,
            sent: vec![],
            counter: 0,
            stream: (0..STREAM_LENGTH).map(|i| (i * 7 + 1) as u8).collect(),
            late: VecDeque::new(),
            disconnected: false,
            model_units: MODEL.encode_utf16().collect(),
            string_units: vec![],
            plant: false,
            image_size: 4_500_000,
            blocks_failed: 0,
        }
    }

    /// Number of leave requests the radio received.
    pub fn leaves(&self) -> usize {
        self.sent.iter().filter(|r| opcode_of(r) == 0x01C6).count()
    }

    fn good_answer(&mut self, request: &[u8]) -> Vec<u8> {
        let op = opcode_of(request);
        if op == 0xFE {
            self.counter = 0;
            return outer(4, 0xFD, RADIO, HOST, 0, &[]);
        }
        self.counter += 1;
        let n = self.counter;
        let payload = &request[17..request.len() - 2];
        let body: Vec<u8> = match op {
            0x0205 if self.plant => [vec![0; 8], MARKER_BLOCK.to_vec()].concat(),
            0x0205 => [vec![0; 8], vec![9; 32]].concat(),
            0x0203 => model_payload(&self.model_units, self.plant),
            // the string answer repeats the index of the request
            0x0201 => {
                let mut b = [vec![0; 4], vec![payload[0], 0, 0, 0], vec![0; 64]].concat();
                for (i, unit) in self.string_units.iter().enumerate() {
                    b[8 + 2 * i..10 + 2 * i].copy_from_slice(&unit.to_le_bytes());
                }
                if self.plant {
                    b[1..4].copy_from_slice(MARKER_STRING_HEAD);
                    b[8..8 + MARKER_STRING_BODY.len()].copy_from_slice(MARKER_STRING_BODY);
                }
                b
            }
            0x01C5 => [vec![0, 0], 185u16.to_le_bytes().to_vec(), vec![5; 185]].concat(),
            0x01D3 => [
                vec![0, 0],
                (self.stream.len() as u32).to_le_bytes().to_vec(),
                self.image_size.to_le_bytes().to_vec(),
            ]
            .concat(),
            0x01C7 => {
                let address = u32::from_le_bytes(payload[6..10].try_into().unwrap());
                let len = u16::from_le_bytes(payload[10..12].try_into().unwrap());
                let end = (address as usize + len as usize).min(self.stream.len());
                let data = &self.stream[(address as usize).min(end)..end];
                let mut b = vec![0];
                b.extend(&payload[..6]);
                b.extend(address.to_le_bytes());
                b.extend((data.len() as u16).to_le_bytes());
                b.extend(data);
                b
            }
            0x01C6 => vec![0],
            _ => vec![],
        };
        answer(op, &body, n)
    }

    pub fn respond(&mut self, request: &[u8]) -> Vec<Vec<u8>> {
        if self.disconnected {
            return vec![];
        }
        self.sent.push(request.to_vec());
        let op = opcode_of(request);
        let mut out: Vec<Vec<u8>> = self.late.drain(..).collect();
        let good = self.good_answer(request);
        if self.fail_at != Some(op) || self.mode == Fail::None {
            out.push(good);
            return out;
        }
        let mut p = good.clone();
        match self.mode {
            Fail::None => unreachable!(),
            Fail::Silent | Fail::LostEnter => {}
            Fail::Late => self.late.push_back(good),
            Fail::WrongNumber(n) => out.push(answer_with_number(&good, n)),
            Fail::WrongOpcode => {
                let f = inner((op | 0x8000) ^ 0x0001, &good[17..good.len() - 2]);
                out.push(outer(4, 0, RADIO, HOST, self.counter, &f));
            }
            Fail::OuterChecksum => {
                p[10] ^= 1;
                out.push(p);
            }
            Fail::InnerChecksum => {
                let n = p.len();
                p[n - 2] ^= 1;
                refresh(&mut p);
                out.push(p);
            }
            Fail::Cut => out.push(p[..p.len() / 2].to_vec()),
            Fail::TooLong => {
                p[8..10].copy_from_slice(&1533u16.to_be_bytes());
                out.push(p);
            }
            Fail::Status(s) => out.push(answer(op, &[s], self.counter)),
            Fail::StatusShort(s) => out.push(answer(op, &[s], self.counter)),
            Fail::NotSupported => {
                out.push(outer(4, 0, RADIO, HOST, self.counter, &inner(0xF001, &[])))
            }
            Fail::TwoTransfers => {
                out.push(p[..13].to_vec());
                out.push(p[13..].to_vec());
            }
            Fail::ZeroTransfer => {
                out.push(vec![]);
                out.push(p);
            }
            Fail::ExtraBytes => {
                p.push(0);
                out.push(p);
            }
            Fail::LateBeforeLeave => {
                if op == 0x01C6 {
                    let late = answer(0x01C7, &[0], self.counter);
                    out.insert(0, late);
                }
                out.push(good);
            }
            Fail::RetryGap => {
                if self.blocks_failed < 2 {
                    self.blocks_failed += 1;
                } else {
                    self.counter += 2;
                    out.push(answer_with_number(&good, self.counter));
                }
            }
            Fail::Disconnect => self.disconnected = true,
        }
        out
    }
}

fn answer_with_number(good: &[u8], number: u16) -> Vec<u8> {
    let mut p = good.to_vec();
    p[6..8].copy_from_slice(&number.to_be_bytes());
    refresh(&mut p);
    p
}
