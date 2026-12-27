//! The two frame layers: the outer packet (12-byte header) and the inner frame, with both checksums.

/// Start byte of the outer packet.
pub(crate) const START: u8 = 0x7E;
/// The host address (source of a request).
pub(crate) const HOST: u8 = 0x20;
/// The radio address (source of an answer).
pub(crate) const RADIO: u8 = 0x10;
/// Outer opcode of the connect request.
pub(crate) const CONNECT: u8 = 0xFE;
/// Outer opcode of the connect-accepted answer.
pub(crate) const CONNECT_ACCEPTED: u8 = 0xFD;
/// Outer opcode of a data packet.
pub(crate) const DATA: u8 = 0x00;
/// Version of the connect request.
const VERSION_CONNECT: u8 = 0;
/// Version of every other request.
const VERSION_REQUEST: u8 = 1;
/// Version of an answer.
pub(crate) const VERSION_ANSWER: u8 = 4;
/// Type byte of the inner frame.
pub(crate) const INNER_TYPE: u8 = 0x02;
/// End byte of the inner frame.
pub(crate) const INNER_END: u8 = 0x03;

/// The fixed selector of a block read request.
pub const BLOCK_SELECTOR: [u8; 6] = [0, 0, 0, 1, 0, 0];

/// The longest block of one block read.
pub const MAX_BLOCK_LENGTH: u16 = 1500;

/// The outer checksum of `packet`: bytes 10-11 count as zero, the little-endian 16-bit words are added (an odd last
/// byte is the low byte of a word), the carries are folded and the result is inverted.
pub fn outer_checksum(packet: &[u8]) -> u16 {
    let mut total: u32 = 0;
    for (i, pair) in packet.chunks(2).enumerate() {
        let (lo, hi) = if i == 5 {
            (0, 0)
        } else {
            (pair[0], pair.get(1).copied().unwrap_or(0))
        };
        total += u32::from(lo) | (u32::from(hi) << 8);
    }
    while total >> 16 != 0 {
        total = (total & 0xFFFF) + (total >> 16);
    }
    !(total as u16)
}

/// The inner checksum: the bitwise NOT of the 8-bit sum of the opcode, length and payload bytes, plus 0x33.
pub fn inner_checksum(opcode: u16, payload: &[u8]) -> u8 {
    let length = (payload.len() as u16).to_le_bytes();
    let sum = opcode
        .to_le_bytes()
        .iter()
        .chain(length.iter())
        .chain(payload)
        .fold(0u8, |a, b| a.wrapping_add(*b));
    (!sum).wrapping_add(0x33)
}

fn outer(version: u8, opcode: u8, inner: &[u8]) -> Vec<u8> {
    let length = (12 + inner.len()) as u16;
    let mut p = vec![START, version, 0, opcode, HOST, RADIO, 0, 0];
    p.extend(length.to_be_bytes());
    p.extend([0, 0]);
    p.extend(inner);
    let c = outer_checksum(&p);
    p[10..12].copy_from_slice(&c.to_le_bytes());
    p
}

/// The connect request: a 12-byte outer packet with no inner frame.
pub fn connect_request() -> Vec<u8> {
    outer(VERSION_CONNECT, CONNECT, &[])
}

/// A data request with the inner `opcode` and `payload`, packet number 0. Building a frame sends nothing: the frame
/// still has to pass the gate.
pub fn data_request(opcode: u16, payload: &[u8]) -> Vec<u8> {
    let mut inner = vec![INNER_TYPE];
    inner.extend(opcode.to_le_bytes());
    inner.extend((payload.len() as u16).to_le_bytes());
    inner.extend(payload);
    inner.push(inner_checksum(opcode, payload));
    inner.push(INNER_END);
    outer(VERSION_REQUEST, DATA, &inner)
}

/// The block read request of `length` bytes at `address`.
pub fn block_request(address: u32, length: u16) -> Vec<u8> {
    let mut payload = BLOCK_SELECTOR.to_vec();
    payload.extend(address.to_le_bytes());
    payload.extend(length.to_le_bytes());
    data_request(0x01C7, &payload)
}

/// True when both checksums of `frame` are right and its sizes agree: the outer length equals the frame size and,
/// behind a header, one inner frame of the declared length fills the rest. It reads only the bytes that are there.
pub(crate) fn envelope_holds(frame: &[u8]) -> bool {
    if frame.len() < 12 {
        return false;
    }
    let declared = usize::from(u16::from_be_bytes([frame[8], frame[9]]));
    let sum = u16::from_le_bytes([frame[10], frame[11]]);
    if declared != frame.len() || sum != outer_checksum(frame) {
        return false;
    }
    let inner = &frame[12..];
    if inner.is_empty() {
        return true;
    }
    if inner.len() < 7 {
        return false;
    }
    let n = usize::from(u16::from_le_bytes([inner[3], inner[4]]));
    if n + 7 != inner.len() {
        return false;
    }
    let opcode = u16::from_le_bytes([inner[1], inner[2]]);
    inner[5 + n] == inner_checksum(opcode, &inner[5..5 + n])
}
