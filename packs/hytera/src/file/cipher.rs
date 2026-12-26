//! The block cipher of the vendor file body: AES-128 with a round count that the caller gives. With 10 rounds it is
//! standard AES-128; the vendor body uses 4. The code is small and has no dependency. The state is column-major,
//! with bytes in file order. The last round has no MixColumns.

/// The standard S-box, computed at build time.
const SBOX: [u8; 256] = build_sbox();
/// The inverse of [`SBOX`].
const INV_SBOX: [u8; 256] = build_inverse(&SBOX);
const RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1B, 0x36];

const fn build_sbox() -> [u8; 256] {
    let mut sbox = [0u8; 256];
    let mut p: u8 = 1;
    let mut q: u8 = 1;
    loop {
        // p times 3 in the field
        p = p ^ (p << 1) ^ if p & 0x80 != 0 { 0x1B } else { 0 };
        // q divided by 3 in the field
        q ^= q << 1;
        q ^= q << 2;
        q ^= q << 4;
        if q & 0x80 != 0 {
            q ^= 0x09;
        }
        let x = q ^ q.rotate_left(1) ^ q.rotate_left(2) ^ q.rotate_left(3) ^ q.rotate_left(4);
        sbox[p as usize] = x ^ 0x63;
        if p == 1 {
            break;
        }
    }
    sbox[0] = 0x63;
    sbox
}

const fn build_inverse(sbox: &[u8; 256]) -> [u8; 256] {
    let mut inv = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        inv[sbox[i] as usize] = i as u8;
        i += 1;
    }
    inv
}

fn xtime(a: u8) -> u8 {
    (a << 1) ^ if a & 0x80 != 0 { 0x1B } else { 0 }
}

fn gmul(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0;
    while b != 0 {
        if b & 1 != 0 {
            r ^= a;
        }
        a = xtime(a);
        b >>= 1;
    }
    r
}

/// The size of a block in bytes.
pub const BLOCK: usize = 16;

/// AES-128 with 1 to 10 rounds, for one key.
pub struct Aes {
    round_keys: Vec<[u8; 16]>,
}

impl Aes {
    /// The cipher for `key` and `rounds`. `None` when `rounds` is 0 or more than 10.
    pub fn new(key: &[u8; 16], rounds: usize) -> Option<Aes> {
        if rounds == 0 || rounds > 10 {
            return None;
        }
        let mut w: Vec<[u8; 4]> = key.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
        for i in 4..4 * (rounds + 1) {
            let mut t = w[i - 1];
            if i % 4 == 0 {
                t = [
                    SBOX[t[1] as usize] ^ RCON[i / 4 - 1],
                    SBOX[t[2] as usize],
                    SBOX[t[3] as usize],
                    SBOX[t[0] as usize],
                ];
            }
            let p = w[i - 4];
            w.push([p[0] ^ t[0], p[1] ^ t[1], p[2] ^ t[2], p[3] ^ t[3]]);
        }
        let round_keys = w
            .chunks(4)
            .map(|c| {
                let mut k = [0u8; 16];
                for (j, word) in c.iter().enumerate() {
                    k[4 * j..4 * j + 4].copy_from_slice(word);
                }
                k
            })
            .collect();
        Some(Aes { round_keys })
    }

    fn rounds(&self) -> usize {
        self.round_keys.len() - 1
    }

    /// Encrypt one block.
    pub fn encrypt_block(&self, block: &[u8; 16]) -> [u8; 16] {
        let mut s = *block;
        add_key(&mut s, &self.round_keys[0]);
        for key in &self.round_keys[1..self.rounds()] {
            sub_bytes(&mut s, &SBOX);
            shift_rows(&mut s);
            mix_columns(&mut s);
            add_key(&mut s, key);
        }
        sub_bytes(&mut s, &SBOX);
        shift_rows(&mut s);
        add_key(&mut s, &self.round_keys[self.rounds()]);
        s
    }

    /// Decrypt one block.
    pub fn decrypt_block(&self, block: &[u8; 16]) -> [u8; 16] {
        let mut s = *block;
        add_key(&mut s, &self.round_keys[self.rounds()]);
        inv_shift_rows(&mut s);
        sub_bytes(&mut s, &INV_SBOX);
        for key in self.round_keys[1..self.rounds()].iter().rev() {
            add_key(&mut s, key);
            inv_mix_columns(&mut s);
            inv_shift_rows(&mut s);
            sub_bytes(&mut s, &INV_SBOX);
        }
        add_key(&mut s, &self.round_keys[0]);
        s
    }

    /// Decrypt the whole blocks of `data` in ECB mode. The bytes after the last whole block stay as they are.
    pub fn decrypt_body(&self, data: &[u8]) -> Vec<u8> {
        self.map_blocks(data, Aes::decrypt_block)
    }

    /// Encrypt the whole blocks of `data` in ECB mode. The bytes after the last whole block stay as they are.
    pub fn encrypt_body(&self, data: &[u8]) -> Vec<u8> {
        self.map_blocks(data, Aes::encrypt_block)
    }

    fn map_blocks(&self, data: &[u8], f: fn(&Aes, &[u8; 16]) -> [u8; 16]) -> Vec<u8> {
        let mut out = data.to_vec();
        let whole = out.len() / BLOCK * BLOCK;
        for chunk in out[..whole].chunks_mut(BLOCK) {
            let mut b = [0u8; 16];
            b.copy_from_slice(chunk);
            chunk.copy_from_slice(&f(self, &b));
        }
        out
    }
}

fn add_key(s: &mut [u8; 16], k: &[u8; 16]) {
    for (a, b) in s.iter_mut().zip(k) {
        *a ^= b;
    }
}

fn sub_bytes(s: &mut [u8; 16], table: &[u8; 256]) {
    for a in s.iter_mut() {
        *a = table[*a as usize];
    }
}

fn shift_rows(s: &mut [u8; 16]) {
    let old = *s;
    for c in 0..4 {
        for r in 0..4 {
            s[4 * c + r] = old[4 * ((c + r) % 4) + r];
        }
    }
}

fn inv_shift_rows(s: &mut [u8; 16]) {
    let old = *s;
    for c in 0..4 {
        for r in 0..4 {
            s[4 * ((c + r) % 4) + r] = old[4 * c + r];
        }
    }
}

fn mix_with(s: &mut [u8; 16], m: [u8; 4]) {
    for c in 0..4 {
        let col = [s[4 * c], s[4 * c + 1], s[4 * c + 2], s[4 * c + 3]];
        for r in 0..4 {
            s[4 * c + r] = gmul(col[0], m[(4 - r) % 4])
                ^ gmul(col[1], m[(5 - r) % 4])
                ^ gmul(col[2], m[(6 - r) % 4])
                ^ gmul(col[3], m[(7 - r) % 4]);
        }
    }
}

fn mix_columns(s: &mut [u8; 16]) {
    mix_with(s, [2, 3, 1, 1]);
}

fn inv_mix_columns(s: &mut [u8; 16]) {
    mix_with(s, [14, 11, 13, 9]);
}

#[cfg(test)]
mod tests {
    use super::*;

    // The public example of FIPS-197, appendix B.
    const KEY: [u8; 16] = [
        0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf, 0x4f,
        0x3c,
    ];
    const PLAIN: [u8; 16] = [
        0x32, 0x43, 0xf6, 0xa8, 0x88, 0x5a, 0x30, 0x8d, 0x31, 0x31, 0x98, 0xa2, 0xe0, 0x37, 0x07,
        0x34,
    ];
    const CIPHER: [u8; 16] = [
        0x39, 0x25, 0x84, 0x1d, 0x02, 0xdc, 0x09, 0xfb, 0xdc, 0x11, 0x85, 0x97, 0x19, 0x6a, 0x0b,
        0x32,
    ];

    #[test]
    fn the_sbox_is_the_standard_one() {
        assert_eq!(SBOX[0x00], 0x63);
        assert_eq!(SBOX[0x01], 0x7C);
        assert_eq!(SBOX[0x53], 0xED);
        assert_eq!(SBOX[0xFF], 0x16);
    }

    #[test]
    fn ten_rounds_give_the_published_vector() {
        let aes = Aes::new(&KEY, 10).unwrap();
        assert_eq!(aes.encrypt_block(&PLAIN), CIPHER);
        assert_eq!(aes.decrypt_block(&CIPHER), PLAIN);
    }

    #[test]
    fn rounds_out_of_range_give_no_cipher() {
        assert!(Aes::new(&KEY, 0).is_none());
        assert!(Aes::new(&KEY, 11).is_none());
    }

    #[test]
    fn four_rounds_invert_for_synthetic_blocks_and_keys() {
        let mut x: u64 = 0x1234_5678_9ABC_DEF1;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for _ in 0..200 {
            let mut key = [0u8; 16];
            let mut block = [0u8; 16];
            for b in key.iter_mut().chain(block.iter_mut()) {
                *b = next() as u8;
            }
            for rounds in 1..=10 {
                let aes = Aes::new(&key, rounds).unwrap();
                assert_eq!(aes.decrypt_block(&aes.encrypt_block(&block)), block);
            }
        }
    }

    #[test]
    fn a_body_keeps_its_tail() {
        let aes = Aes::new(&KEY, 4).unwrap();
        let data: Vec<u8> = (0..37u8).collect();
        let enc = aes.encrypt_body(&data);
        assert_eq!(&enc[32..], &data[32..]);
        assert_ne!(&enc[..32], &data[..32]);
        assert_eq!(aes.decrypt_body(&enc), data);
    }
}
