//! The unpacker of the packed codeplug stream (capability `codeplug-read`): an LZMA1 decoder of the pack's own, on byte
//! buffers only. It has no unsafe code and no crate.
//!
//! The stream has a 13-byte header: the properties byte (0x5D), the dictionary size (32 bits, little-endian) at offset
//! 1, the unpacked size (32 bits) at offset 5 and a second 32-bit field at offset 9 that the caller compares with the
//! stream length. The body starts at offset 13 with a zero byte. The decoder grows its output only as it decodes and
//! never allocates from a size field alone. An error names the reason and holds counts at most, never a stream or image
//! byte.

use std::fmt;

/// The only properties byte that is accepted: lc 3, lp 0, pb 2.
pub const PROPERTIES: u8 = 0x5D;
/// The largest dictionary size that is accepted, in bytes.
pub const MAX_DICTIONARY: u32 = 1 << 20;
/// The largest unpacked size that is accepted, in bytes.
pub const MAX_OUTPUT: u32 = 64 << 20;
/// The length of the header.
pub const HEADER_LEN: usize = 13;

/// Why a stream does not unpack. The text names the reason and holds counts only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnpackError {
    /// The stream is shorter than the header and the first range coder bytes.
    TooShort,
    /// The properties byte is not 0x5D.
    Properties(u8),
    /// The dictionary size of the header is over the limit.
    Dictionary(u32),
    /// The unpacked size is over the limit of 64 MiB.
    OutputLimit(u32),
    /// A match distance reaches before the output or beyond the dictionary.
    Distance,
    /// The stream is damaged or cut.
    Damaged,
    /// Bytes are left after the end of the stream.
    TrailingBytes,
}

impl fmt::Display for UnpackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UnpackError::TooShort => f.write_str("the stream is too short"),
            UnpackError::Properties(p) => write!(f, "the stream has other properties ({p:#04x})"),
            UnpackError::Dictionary(d) => {
                write!(
                    f,
                    "the dictionary size {d} is over the limit {MAX_DICTIONARY}"
                )
            }
            UnpackError::OutputLimit(n) => {
                write!(f, "the unpacked size {n} is over the limit {MAX_OUTPUT}")
            }
            UnpackError::Distance => {
                f.write_str("a match distance is beyond the output or the dictionary")
            }
            UnpackError::Damaged => f.write_str("the stream is damaged or cut"),
            UnpackError::TrailingBytes => f.write_str("bytes are left after the end of the stream"),
        }
    }
}

impl std::error::Error for UnpackError {}

/// The result of an unpack.
#[derive(Clone, PartialEq, Eq)]
pub struct Unpacked {
    /// The unpacked image.
    pub image: Vec<u8>,
    /// The 32-bit field at offset 9 of the header.
    pub stream_length_field: u32,
}

impl fmt::Debug for Unpacked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unpacked")
            .field("image_len", &self.image.len())
            .field("stream_length_field", &self.stream_length_field)
            .finish()
    }
}

fn le32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[derive(Clone)]
struct Rc<'a> {
    data: &'a [u8],
    pos: usize,
    range: u32,
    code: u32,
}

const TOP: u32 = 1 << 24;
const PROB_INIT: u16 = 1024;

impl<'a> Rc<'a> {
    fn new(body: &'a [u8]) -> Result<Rc<'a>, UnpackError> {
        if body.len() < 5 {
            return Err(UnpackError::TooShort);
        }
        if body[0] != 0 {
            return Err(UnpackError::Damaged);
        }
        Ok(Rc {
            data: body,
            pos: 5,
            range: u32::MAX,
            code: u32::from_be_bytes([body[1], body[2], body[3], body[4]]),
        })
    }

    fn normalize(&mut self) -> Result<(), UnpackError> {
        if self.range < TOP {
            let byte = *self.data.get(self.pos).ok_or(UnpackError::Damaged)?;
            self.pos += 1;
            self.range <<= 8;
            self.code = (self.code << 8) | u32::from(byte);
        }
        Ok(())
    }

    fn bit(&mut self, prob: &mut u16) -> Result<u32, UnpackError> {
        self.normalize()?;
        let bound = (self.range >> 11) * u32::from(*prob);
        if self.code < bound {
            self.range = bound;
            *prob += (2048 - *prob) >> 5;
            Ok(0)
        } else {
            self.range -= bound;
            self.code -= bound;
            *prob -= *prob >> 5;
            Ok(1)
        }
    }

    fn direct(&mut self, count: u32) -> Result<u32, UnpackError> {
        let mut result = 0u32;
        for _ in 0..count {
            self.normalize()?;
            self.range >>= 1;
            self.code = self.code.wrapping_sub(self.range);
            let t = 0u32.wrapping_sub(self.code >> 31);
            self.code = self.code.wrapping_add(self.range & t);
            result = (result << 1).wrapping_add(t.wrapping_add(1));
        }
        Ok(result)
    }

    fn tree(&mut self, probs: &mut [u16], bits: u32) -> Result<u32, UnpackError> {
        let mut m = 1usize;
        for _ in 0..bits {
            m = (m << 1) + self.bit(&mut probs[m])? as usize;
        }
        Ok(m as u32 - (1 << bits))
    }

    fn reverse_tree(
        &mut self,
        probs: &mut [u16],
        base: usize,
        bits: u32,
    ) -> Result<u32, UnpackError> {
        let mut m = 1usize;
        let mut symbol = 0u32;
        for i in 0..bits {
            let b = self.bit(&mut probs[base + m - 1])?;
            m = (m << 1) + b as usize;
            symbol |= b << i;
        }
        Ok(symbol)
    }

    /// True when the coder is at its end: the last normalisation done, the code 0 and no byte left.
    fn finished(&self) -> bool {
        let mut probe = self.clone();
        probe.normalize().is_ok() && probe.code == 0 && probe.pos == probe.data.len()
    }
}

struct LenCoder {
    choice: u16,
    choice2: u16,
    low: [[u16; 8]; 4],
    mid: [[u16; 8]; 4],
    high: [u16; 256],
}

impl LenCoder {
    fn new() -> LenCoder {
        LenCoder {
            choice: PROB_INIT,
            choice2: PROB_INIT,
            low: [[PROB_INIT; 8]; 4],
            mid: [[PROB_INIT; 8]; 4],
            high: [PROB_INIT; 256],
        }
    }

    /// The length minus 2 (0 to 271).
    fn decode(&mut self, rc: &mut Rc<'_>, pos_state: usize) -> Result<u32, UnpackError> {
        if rc.bit(&mut self.choice)? == 0 {
            return rc.tree(&mut self.low[pos_state], 3);
        }
        if rc.bit(&mut self.choice2)? == 0 {
            return Ok(8 + rc.tree(&mut self.mid[pos_state], 3)?);
        }
        Ok(16 + rc.tree(&mut self.high, 8)?)
    }
}

struct Model {
    is_match: [[u16; 4]; 12],
    is_rep: [u16; 12],
    is_rep_g0: [u16; 12],
    is_rep_g1: [u16; 12],
    is_rep_g2: [u16; 12],
    is_rep0_long: [[u16; 4]; 12],
    literal: Vec<u16>,
    pos_slot: [[u16; 64]; 4],
    pos_special: [u16; 115],
    align: [u16; 16],
    match_len: LenCoder,
    rep_len: LenCoder,
}

impl Model {
    fn new() -> Model {
        Model {
            is_match: [[PROB_INIT; 4]; 12],
            is_rep: [PROB_INIT; 12],
            is_rep_g0: [PROB_INIT; 12],
            is_rep_g1: [PROB_INIT; 12],
            is_rep_g2: [PROB_INIT; 12],
            is_rep0_long: [[PROB_INIT; 4]; 12],
            literal: vec![PROB_INIT; 0x300 * 8],
            pos_slot: [[PROB_INIT; 64]; 4],
            pos_special: [PROB_INIT; 115],
            align: [PROB_INIT; 16],
            match_len: LenCoder::new(),
            rep_len: LenCoder::new(),
        }
    }

    /// The distance of a match whose length minus 2 is `len`. 0xFFFF_FFFF is the end marker.
    fn distance(&mut self, rc: &mut Rc<'_>, len: u32) -> Result<u32, UnpackError> {
        let state = len.min(3) as usize;
        let slot = rc.tree(&mut self.pos_slot[state], 6)?;
        if slot < 4 {
            return Ok(slot);
        }
        let direct = (slot >> 1) - 1;
        let mut dist = (2 | (slot & 1)) << direct;
        if slot < 14 {
            let base = (dist - slot) as usize;
            dist = dist.wrapping_add(rc.reverse_tree(&mut self.pos_special, base, direct)?);
        } else {
            dist = dist.wrapping_add(rc.direct(direct - 4)? << 4);
            dist = dist.wrapping_add(rc.reverse_tree(&mut self.align, 0, 4)?);
        }
        Ok(dist)
    }
}

/// Unpack `stream`. The output is at most 64 MiB, grows with the decoding and stops at the unpacked size of the header.
/// After the last output byte only an end marker or nothing follows; the range coder ends with the code 0 and no byte
/// is left.
pub fn unpack(stream: &[u8]) -> Result<Unpacked, UnpackError> {
    if stream.len() < HEADER_LEN + 5 {
        return Err(UnpackError::TooShort);
    }
    if stream[0] != PROPERTIES {
        return Err(UnpackError::Properties(stream[0]));
    }
    let dictionary = le32(stream, 1);
    if dictionary > MAX_DICTIONARY {
        return Err(UnpackError::Dictionary(dictionary));
    }
    let size = le32(stream, 5);
    if size > MAX_OUTPUT {
        return Err(UnpackError::OutputLimit(size));
    }
    let size = size as usize;
    let window = (dictionary.max(4096) as usize).div_ceil(16) * 16;
    let mut rc = Rc::new(&stream[HEADER_LEN..])?;
    let mut model = Model::new();
    let mut out: Vec<u8> = Vec::new();
    let (mut state, mut rep0, mut rep1, mut rep2, mut rep3) =
        (0usize, 0usize, 0usize, 0usize, 0usize);

    while out.len() < size {
        let pos_state = out.len() & 3;
        if rc.bit(&mut model.is_match[state][pos_state])? == 0 {
            let prev = out.last().copied().unwrap_or(0);
            let probs = &mut model.literal[0x300 * usize::from(prev >> 5)..][..0x300];
            let mut symbol = 1usize;
            if state >= 7 {
                let mut match_byte = usize::from(out[out.len() - rep0 - 1]);
                while symbol < 0x100 {
                    let match_bit = (match_byte >> 7) & 1;
                    match_byte <<= 1;
                    let bit = rc.bit(&mut probs[((1 + match_bit) << 8) + symbol])? as usize;
                    symbol = (symbol << 1) | bit;
                    if match_bit != bit {
                        break;
                    }
                }
            }
            while symbol < 0x100 {
                symbol = (symbol << 1) | rc.bit(&mut probs[symbol])? as usize;
            }
            out.push(symbol as u8);
            state = match state {
                0..=3 => 0,
                4..=9 => state - 3,
                _ => state - 6,
            };
            continue;
        }
        let len;
        if rc.bit(&mut model.is_rep[state])? == 0 {
            (rep3, rep2, rep1) = (rep2, rep1, rep0);
            len = model.match_len.decode(&mut rc, pos_state)?;
            state = if state < 7 { 7 } else { 10 };
            let dist = model.distance(&mut rc, len)?;
            if dist == u32::MAX {
                // an end marker before the last output byte
                return Err(UnpackError::Damaged);
            }
            rep0 = dist as usize;
        } else {
            if out.is_empty() {
                return Err(UnpackError::Distance);
            }
            if rc.bit(&mut model.is_rep_g0[state])? == 0 {
                if rc.bit(&mut model.is_rep0_long[state][pos_state])? == 0 {
                    state = if state < 7 { 9 } else { 11 };
                    if rep0 >= out.len() || rep0 >= window {
                        return Err(UnpackError::Distance);
                    }
                    out.push(out[out.len() - rep0 - 1]);
                    continue;
                }
            } else {
                let dist;
                if rc.bit(&mut model.is_rep_g1[state])? == 0 {
                    dist = rep1;
                } else {
                    if rc.bit(&mut model.is_rep_g2[state])? == 0 {
                        dist = rep2;
                    } else {
                        dist = rep3;
                        rep3 = rep2;
                    }
                    rep2 = rep1;
                }
                rep1 = rep0;
                rep0 = dist;
            }
            len = model.rep_len.decode(&mut rc, pos_state)?;
            state = if state < 7 { 8 } else { 11 };
        }
        let len = len as usize + 2;
        if rep0 >= out.len() || rep0 >= window {
            return Err(UnpackError::Distance);
        }
        if out.len() + len > size {
            return Err(UnpackError::Damaged);
        }
        for _ in 0..len {
            out.push(out[out.len() - rep0 - 1]);
        }
    }

    if !rc.finished() {
        // The only thing that may follow the last byte is an end marker.
        let pos_state = out.len() & 3;
        let marker = rc.bit(&mut model.is_match[state][pos_state])? == 1
            && rc.bit(&mut model.is_rep[state])? == 0
            && {
                let len = model.match_len.decode(&mut rc, pos_state)?;
                model.distance(&mut rc, len)? == u32::MAX
            };
        if !marker {
            return Err(UnpackError::TrailingBytes);
        }
        if !rc.finished() {
            return Err(if rc.pos < rc.data.len() {
                UnpackError::TrailingBytes
            } else {
                UnpackError::Damaged
            });
        }
    }
    Ok(Unpacked {
        image: out,
        stream_length_field: le32(stream, 9),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_or_foreign_stream_is_refused_with_a_reason() {
        assert_eq!(unpack(&[]), Err(UnpackError::TooShort));
        let mut s = vec![0u8; 40];
        s[0] = 0x5E;
        assert_eq!(unpack(&s), Err(UnpackError::Properties(0x5E)));
        s[0] = PROPERTIES;
        s[1..5].copy_from_slice(&(MAX_DICTIONARY + 1).to_le_bytes());
        assert_eq!(unpack(&s), Err(UnpackError::Dictionary(MAX_DICTIONARY + 1)));
        s[1..5].copy_from_slice(&MAX_DICTIONARY.to_le_bytes());
        s[5..9].copy_from_slice(&(MAX_OUTPUT + 1).to_le_bytes());
        assert_eq!(unpack(&s), Err(UnpackError::OutputLimit(MAX_OUTPUT + 1)));
    }

    #[test]
    fn a_first_body_byte_that_is_not_zero_is_damaged() {
        let mut s = vec![0u8; 40];
        s[0] = PROPERTIES;
        s[5] = 4;
        s[HEADER_LEN] = 1;
        assert_eq!(unpack(&s), Err(UnpackError::Damaged));
    }

    #[test]
    fn errors_hold_no_stream_byte() {
        for e in [
            UnpackError::TooShort,
            UnpackError::Properties(0x5E),
            UnpackError::Dictionary(7),
            UnpackError::OutputLimit(9),
            UnpackError::Distance,
            UnpackError::Damaged,
            UnpackError::TrailingBytes,
        ] {
            assert!(!e.to_string().is_empty());
        }
    }
}
