//! Vendor codeplug files (capability `vendor-file`): a protected vendor container, a plain factory container and a
//! bare image. The code works on byte buffers only. It does no file, network or device I/O. It treats the image as
//! opaque, apart from four header values. The facts of the layout are in `openspec/specs/vendor-file/spec.md`.

mod cipher;
mod format;

pub use cipher::Aes;
pub use format::VendorFileFormat;

/// The fixed 16-byte key of the body of a protected vendor container. It is the only place in the repository that
/// holds its value. Everything else refers to this constant by name. One key for all models is unconfirmed.
pub const FIXED_KEY: [u8; 16] = *b"HYTERACPSENCRYPT";

/// The round count of the body cipher: AES-128 with 4 rounds instead of 10.
pub const BODY_ROUNDS: usize = 4;

/// The marker at offset 0 of a container: the text HYTERARCDB in UTF-16LE, 10 characters, no terminator.
pub const MARKER: [u8; 20] = *b"H\0Y\0T\0E\0R\0A\0R\0C\0D\0B\0";
/// The tag of section A.
pub const TAG_A: u32 = 0xFFFF_0002;
/// The tag of section B.
pub const TAG_B: u32 = 0xFFFF_0003;
/// The tag of the data (the body).
pub const TAG_DATA: u32 = 0xFFFF_0001;
/// The container version that hydra knows.
pub const KNOWN_VERSION: u32 = 2;

const OFFSET_VERSION: usize = 0x14;
const OFFSET_TOTAL: usize = 0x18;
const OFFSET_TAG_A: usize = 0x1C;
const FIXED_HEADER: usize = 0x24;
const MAGIC: &[u8; 4] = b"RCDB";

/// The kind of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A container with an encrypted body.
    Protected,
    /// A container whose body is a clear image.
    Plain,
    /// An image with no container.
    Bare,
}

impl Kind {
    /// The name of the kind, as the conformance MANIFEST writes it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Protected => "protected",
            Kind::Plain => "plain",
            Kind::Bare => "bare",
        }
    }
}

/// A damage of a container. The file is refused and no result is guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Damage {
    /// The file ends inside a header field (a tag or a length).
    HeaderTooShort,
    /// A section tag is wrong or not in its place. `offset` is where the tag is.
    WrongTag { offset: usize },
    /// The file ends inside the payload of section A or section B.
    SectionTooShort,
    /// The file ends inside the body.
    BodyTooShort,
}

/// The reason why a buffer gives no file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileError {
    /// The buffer is none of the three kinds.
    KindNotKnown,
    /// The container is damaged.
    Damaged(Damage),
    /// The body of a protected container did not decrypt to an image. This is not a claim of damage: a file for
    /// another key looks the same.
    NotDecrypted,
    /// The image has the magic in place, but bytes 0 and 1 are not a variant that hydra knows.
    VariantNotKnown,
    /// A rebuilt file would not fit a 32-bit length.
    TooLarge,
    /// On a rebuild with a shorter image, the total size field is too small to go down by the same difference.
    TotalSizeTooSmall,
}

impl FileError {
    /// A short stable name of the reason, as the conformance MANIFEST writes it.
    pub fn reason(&self) -> &'static str {
        match self {
            FileError::KindNotKnown => "kind_not_known",
            FileError::Damaged(Damage::HeaderTooShort) => "header_too_short",
            FileError::Damaged(Damage::WrongTag { .. }) => "wrong_tag",
            FileError::Damaged(Damage::SectionTooShort) => "section_too_short",
            FileError::Damaged(Damage::BodyTooShort) => "body_too_short",
            FileError::NotDecrypted => "not_decrypted",
            FileError::VariantNotKnown => "variant_not_known",
            FileError::TooLarge => "too_large",
            FileError::TotalSizeTooSmall => "total_size_too_small",
        }
    }

    /// The offset in the file that the reason names, 0 when it names none.
    pub fn offset(&self) -> usize {
        match self {
            FileError::Damaged(Damage::WrongTag { offset }) => *offset,
            _ => 0,
        }
    }
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            FileError::KindNotKnown => "kind not known",
            FileError::Damaged(Damage::HeaderTooShort) => {
                "damaged: the file ends inside a header field"
            }
            FileError::Damaged(Damage::WrongTag { .. }) => {
                "damaged: a section tag is wrong or not in its place"
            }
            FileError::Damaged(Damage::SectionTooShort) => {
                "damaged: the file ends inside a section"
            }
            FileError::Damaged(Damage::BodyTooShort) => "damaged: the file ends inside the body",
            FileError::NotDecrypted => "the body did not decrypt to an image",
            FileError::VariantNotKnown => "image variant not known",
            FileError::TooLarge => "the file would be larger than 32-bit lengths allow",
            FileError::TotalSizeTooSmall => {
                "the total size field is too small for the shorter image"
            }
        })
    }
}

impl std::error::Error for FileError {}

/// A finding: an unusual but readable file. It is not damage. Every byte is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finding {
    /// The container version is not 2.
    UnknownVersion(u32),
    /// The total size field is not the file size.
    TotalSizeMismatch { field: u32, actual: usize },
    /// The file has bytes after the body. `length` is their count.
    ExtraBytes { length: usize },
}

impl Finding {
    /// A short stable name of the finding, as the conformance MANIFEST writes it.
    pub fn name(&self) -> &'static str {
        match self {
            Finding::UnknownVersion(_) => "version",
            Finding::TotalSizeMismatch { .. } => "total_size",
            Finding::ExtraBytes { .. } => "extra_bytes",
        }
    }
}

/// The fields of a container.
#[derive(Clone, PartialEq, Eq)]
pub struct Container {
    /// The container version at 0x14 (2 is the version that is seen; unconfirmed).
    pub version: u32,
    /// The total size field at 0x18 (its meaning is unconfirmed).
    pub total_size: u32,
    /// The payload of section A, opaque.
    pub section_a: Vec<u8>,
    /// The payload of section B, opaque.
    pub section_b: Vec<u8>,
    /// The body length D.
    pub body_length: u32,
    /// The offset of the body in the file.
    pub body_offset: usize,
    /// The bytes before the body, copied again on a rebuild.
    head: Vec<u8>,
}

/// The lengths of the opaque bytes, never the bytes.
impl std::fmt::Debug for Container {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Container")
            .field("version", &self.version)
            .field("total_size", &self.total_size)
            .field("section_a", &format_args!("{} bytes", self.section_a.len()))
            .field("section_b", &format_args!("{} bytes", self.section_b.len()))
            .field("body_length", &self.body_length)
            .field("body_offset", &self.body_offset)
            .finish_non_exhaustive()
    }
}

/// A value of the image header: its raw bytes and its text.
#[derive(Clone, PartialEq, Eq)]
pub struct HeaderValue {
    /// The raw bytes. Empty when the image is too short for the value.
    pub raw: Vec<u8>,
    /// The text, or `None` when the value is not valid text or the image is too short.
    pub text: Option<String>,
}

/// The length of the value, never its bytes or its text: the display name sits in the record data.
impl std::fmt::Debug for HeaderValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeaderValue")
            .field("raw", &format_args!("{} bytes", self.raw.len()))
            .field("is_text", &self.text.is_some())
            .finish()
    }
}

/// The four header values that hydra returns. All are unconfirmed. The rest of the header is opaque here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageHeader {
    /// The model code at 0x0B: 16 bytes of ASCII.
    pub model_code: HeaderValue,
    /// The model string at 0x3C: 28 bytes of ASCII, NUL padded.
    pub model_string: HeaderValue,
    /// The firmware version at 0x6C: 12 bytes of ASCII.
    pub firmware_version: HeaderValue,
    /// The display name at 0x322: 32 bytes of UTF-16LE, ended by NUL.
    pub display_name: HeaderValue,
}

impl ImageHeader {
    fn read(image: &[u8]) -> ImageHeader {
        ImageHeader {
            model_code: ascii_value(image, 0x0B, 16),
            model_string: ascii_value(image, 0x3C, 28),
            firmware_version: ascii_value(image, 0x6C, 12),
            display_name: utf16_value(image, 0x322, 32),
        }
    }
}

fn raw_of(image: &[u8], offset: usize, length: usize) -> Option<&[u8]> {
    image.get(offset..offset.checked_add(length)?)
}

fn ascii_value(image: &[u8], offset: usize, length: usize) -> HeaderValue {
    let Some(raw) = raw_of(image, offset, length) else {
        return HeaderValue {
            raw: Vec::new(),
            text: None,
        };
    };
    let end = raw.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1);
    let text = raw[..end]
        .is_ascii()
        .then(|| String::from_utf8_lossy(&raw[..end]).into_owned());
    HeaderValue {
        raw: raw.to_vec(),
        text,
    }
}

fn utf16_value(image: &[u8], offset: usize, length: usize) -> HeaderValue {
    let Some(raw) = raw_of(image, offset, length) else {
        return HeaderValue {
            raw: Vec::new(),
            text: None,
        };
    };
    let units: Vec<u16> = raw
        .chunks(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|u| *u != 0)
        .collect();
    HeaderValue {
        raw: raw.to_vec(),
        text: String::from_utf16(&units).ok(),
    }
}

/// An opened file.
#[derive(Clone, PartialEq, Eq)]
pub struct VendorFile {
    /// The kind.
    pub kind: Kind,
    /// The container fields. `None` for a bare image.
    pub container: Option<Container>,
    /// The clear image, byte for byte.
    pub image: Vec<u8>,
    /// The four header values of the image.
    pub header: ImageHeader,
    /// The findings.
    pub findings: Vec<Finding>,
    /// The bytes after the body. They are kept on a rebuild.
    pub extra: Vec<u8>,
}

/// The lengths of the image and of the extra bytes, never the bytes.
impl std::fmt::Debug for VendorFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VendorFile")
            .field("kind", &self.kind)
            .field("container", &self.container)
            .field("image", &format_args!("{} bytes", self.image.len()))
            .field("header", &self.header)
            .field("findings", &self.findings)
            .field("extra", &format_args!("{} bytes", self.extra.len()))
            .finish()
    }
}

struct Layout {
    version: u32,
    total: u32,
    a: std::ops::Range<usize>,
    b: std::ops::Range<usize>,
    d: u32,
    body: std::ops::Range<usize>,
}

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    let b = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub(crate) fn has_marker(bytes: &[u8]) -> bool {
    bytes.starts_with(&MARKER)
}

pub(crate) fn has_magic(image: &[u8]) -> bool {
    image.get(2..6) == Some(MAGIC.as_slice())
}

fn short(d: Damage) -> FileError {
    FileError::Damaged(d)
}

fn tag_at(bytes: &[u8], offset: usize, tag: u32) -> Result<(), FileError> {
    if u32_at(bytes, offset) == Some(tag) {
        Ok(())
    } else {
        Err(short(Damage::WrongTag { offset }))
    }
}

/// Find the sections and the body of a buffer that has the marker.
fn locate(bytes: &[u8]) -> Result<Layout, FileError> {
    let (Some(version), Some(total), Some(tag_a), Some(n)) = (
        u32_at(bytes, OFFSET_VERSION),
        u32_at(bytes, OFFSET_TOTAL),
        u32_at(bytes, OFFSET_TAG_A),
        u32_at(bytes, OFFSET_TAG_A + 4),
    ) else {
        return Err(short(Damage::HeaderTooShort));
    };
    if tag_a != TAG_A {
        return Err(short(Damage::WrongTag {
            offset: OFFSET_TAG_A,
        }));
    }
    let a_end = FIXED_HEADER
        .checked_add(n as usize)
        .filter(|e| *e <= bytes.len())
        .ok_or(short(Damage::SectionTooShort))?;
    // the tag and the length of section B
    let Some(m) = u32_at(bytes, a_end + 4) else {
        return Err(short(Damage::HeaderTooShort));
    };
    tag_at(bytes, a_end, TAG_B)?;
    let b_start = a_end + 8;
    let b_end = b_start
        .checked_add(m as usize)
        .filter(|e| *e <= bytes.len())
        .ok_or(short(Damage::SectionTooShort))?;
    // the tag and the length of the data
    let Some(d) = u32_at(bytes, b_end + 4) else {
        return Err(short(Damage::HeaderTooShort));
    };
    tag_at(bytes, b_end, TAG_DATA)?;
    let body_start = b_end + 8;
    let body_end = body_start
        .checked_add(d as usize)
        .filter(|e| *e <= bytes.len())
        .ok_or(short(Damage::BodyTooShort))?;
    Ok(Layout {
        version,
        total,
        a: FIXED_HEADER..a_end,
        b: b_start..b_end,
        d,
        body: body_start..body_end,
    })
}

/// The kind of a buffer. A container is plain when its body, before any decryption, holds the magic at body bytes 2
/// to 5. A damaged container gives its damage. A buffer that is none of the three kinds gives `KindNotKnown`.
pub fn detect_kind(bytes: &[u8]) -> Result<Kind, FileError> {
    if has_marker(bytes) {
        let layout = locate(bytes)?;
        Ok(if has_magic(&bytes[layout.body]) {
            Kind::Plain
        } else {
            Kind::Protected
        })
    } else if has_magic(bytes) {
        Ok(Kind::Bare)
    } else {
        Err(FileError::KindNotKnown)
    }
}

/// Check a clear image: the magic in place, then the variant bytes.
fn check_image(image: &[u8], kind: Kind) -> Result<(), FileError> {
    if !has_magic(image) {
        // For a plain container or a bare image, the magic was the test of the kind, so this is the protected case.
        debug_assert_eq!(kind, Kind::Protected);
        return Err(FileError::NotDecrypted);
    }
    if image[..2] != [0x16, 0x01] {
        return Err(FileError::VariantNotKnown);
    }
    Ok(())
}

fn body_cipher(key: &[u8; 16]) -> Aes {
    Aes::new(key, BODY_ROUNDS).expect("the body round count is in range")
}

/// Open a buffer. The key is for the body of a protected container.
pub fn parse_with_key(bytes: &[u8], key: &[u8; 16]) -> Result<VendorFile, FileError> {
    if !has_marker(bytes) {
        if !has_magic(bytes) {
            return Err(FileError::KindNotKnown);
        }
        check_image(bytes, Kind::Bare)?;
        return Ok(VendorFile {
            kind: Kind::Bare,
            container: None,
            image: bytes.to_vec(),
            header: ImageHeader::read(bytes),
            findings: Vec::new(),
            extra: Vec::new(),
        });
    }
    let layout = locate(bytes)?;
    let body = &bytes[layout.body.clone()];
    let (kind, image) = if has_magic(body) {
        (Kind::Plain, body.to_vec())
    } else {
        (Kind::Protected, body_cipher(key).decrypt_body(body))
    };
    check_image(&image, kind)?;
    let mut findings = Vec::new();
    if layout.version != KNOWN_VERSION {
        findings.push(Finding::UnknownVersion(layout.version));
    }
    if layout.total as usize != bytes.len() {
        findings.push(Finding::TotalSizeMismatch {
            field: layout.total,
            actual: bytes.len(),
        });
    }
    let extra = bytes[layout.body.end..].to_vec();
    if !extra.is_empty() {
        findings.push(Finding::ExtraBytes {
            length: extra.len(),
        });
    }
    Ok(VendorFile {
        kind,
        container: Some(Container {
            version: layout.version,
            total_size: layout.total,
            section_a: bytes[layout.a].to_vec(),
            section_b: bytes[layout.b].to_vec(),
            body_length: layout.d,
            body_offset: layout.body.start,
            head: bytes[..layout.body.start].to_vec(),
        }),
        header: ImageHeader::read(&image),
        image,
        findings,
        extra,
    })
}

/// Open a buffer with the fixed key.
pub fn parse(bytes: &[u8]) -> Result<VendorFile, FileError> {
    parse_with_key(bytes, &FIXED_KEY)
}

/// Build the file bytes again from an opened file. Parse then build gives the input bytes.
pub fn build_with_key(file: &VendorFile, key: &[u8; 16]) -> Result<Vec<u8>, FileError> {
    build_with_image(file, &file.image, key)
}

/// Build the file bytes with another image. The body is encrypted again for a protected container. When the image
/// length changes, D is set to the new length and the total size field changes by the same difference. Every other
/// header byte and the extra bytes are copied unchanged.
pub fn build_with_image(
    file: &VendorFile,
    image: &[u8],
    key: &[u8; 16],
) -> Result<Vec<u8>, FileError> {
    let Some(c) = &file.container else {
        return Ok(image.to_vec());
    };
    let d = u32::try_from(image.len()).map_err(|_| FileError::TooLarge)?;
    let total = i64::from(c.total_size) + i64::from(d) - i64::from(c.body_length);
    if total < 0 {
        return Err(FileError::TotalSizeTooSmall);
    }
    let total = u32::try_from(total).map_err(|_| FileError::TooLarge)?;
    let mut out = c.head.clone();
    out[OFFSET_TOTAL..OFFSET_TOTAL + 4].copy_from_slice(&total.to_le_bytes());
    let d_at = c.body_offset - 4;
    out[d_at..d_at + 4].copy_from_slice(&d.to_le_bytes());
    match file.kind {
        Kind::Protected => out.extend_from_slice(&body_cipher(key).encrypt_body(image)),
        _ => out.extend_from_slice(image),
    }
    out.extend_from_slice(&file.extra);
    Ok(out)
}

/// Build with the fixed key.
pub fn build(file: &VendorFile) -> Result<Vec<u8>, FileError> {
    build_with_key(file, &FIXED_KEY)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic clear image of `len` bytes.
    fn image(len: usize) -> Vec<u8> {
        let mut v: Vec<u8> = (0..len).map(|i| (i * 7 + 3) as u8).collect();
        v[..6].copy_from_slice(&[0x16, 0x01, b'R', b'C', b'D', b'B']);
        v
    }

    fn container(version: u32, body: &[u8]) -> Vec<u8> {
        let mut v = MARKER.to_vec();
        v.extend_from_slice(&version.to_le_bytes());
        v.extend_from_slice(&0u32.to_le_bytes());
        v.extend_from_slice(&TAG_A.to_le_bytes());
        v.extend_from_slice(&3u32.to_le_bytes());
        v.extend_from_slice(&[1, 2, 3]);
        v.extend_from_slice(&TAG_B.to_le_bytes());
        v.extend_from_slice(&2u32.to_le_bytes());
        v.extend_from_slice(&[4, 5]);
        v.extend_from_slice(&TAG_DATA.to_le_bytes());
        v.extend_from_slice(&(body.len() as u32).to_le_bytes());
        v.extend_from_slice(body);
        let total = v.len() as u32;
        v[OFFSET_TOTAL..OFFSET_TOTAL + 4].copy_from_slice(&total.to_le_bytes());
        v
    }

    #[test]
    fn a_protected_container_decodes_through_the_fixed_key_and_builds_again() {
        for len in [0x400usize, 0x3F3] {
            let img = image(len);
            let body = body_cipher(&FIXED_KEY).encrypt_body(&img);
            let file = container(2, &body);
            let opened = parse(&file).unwrap();
            assert_eq!(opened.kind, Kind::Protected);
            assert_eq!(opened.image, img);
            assert!(opened.findings.is_empty());
            assert_eq!(build(&opened).unwrap(), file);
        }
    }

    #[test]
    fn the_fixed_key_is_not_in_the_clear_image_path() {
        let img = image(64);
        let file = container(2, &img);
        assert_eq!(detect_kind(&file), Ok(Kind::Plain));
        assert_eq!(parse(&file).unwrap().image, img);
    }

    #[test]
    fn a_wrong_key_is_not_damage() {
        let img = image(64);
        let body = body_cipher(&[9u8; 16]).encrypt_body(&img);
        assert_eq!(parse(&container(2, &body)), Err(FileError::NotDecrypted));
    }
}
