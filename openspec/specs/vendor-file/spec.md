# vendor-file Specification

## Purpose

Open the codeplug files that the vendor software saves, and bare images. A file is a protected vendor container, a
plain factory container or a bare image. The pack gives the image byte for byte, the container fields and four
image header values, and it refuses damage with a stated reason. It works on byte buffers only and sends nothing.
The image is opaque here: the directory and the tables belong to later capabilities, and the private values of the
image header belong to `secret-data`. The compressed stream that some radios send belongs to `codeplug-read`.

Source kinds: "analysis of the vendor software" for confirmed layout facts, "analysis of vendor files" for facts
that files showed and no other source confirmed. Those are marked unconfirmed.

## Requirements

### Requirement: H7.1 File kinds
The pack SHALL detect the kind of a byte buffer by content, as a protected vendor container, a plain factory
container or a bare image. A plain body SHALL NOT be decrypted.

Tests: `each_valid_file_is_detected_as_its_kind`, `a_plain_body_is_not_decrypted`

#### Scenario: Marker
- **WHEN** a buffer starts with the 20-byte marker: the text HYTERARCDB in UTF-16LE, 10 characters, no terminator (confirmed; source kind: analysis of the vendor software)
- **THEN** it is a container

#### Scenario: Bare image
- **WHEN** a buffer has no marker and holds ASCII RCDB at bytes 2 to 5 (unconfirmed; source kind: analysis of vendor files)
- **THEN** it is a bare image

#### Scenario: Plain body
- **WHEN** a container body, before any decryption, holds ASCII RCDB at body bytes 2 to 5 (unconfirmed; source kind: analysis of vendor files)
- **THEN** the kind is plain, the image is the body unchanged, and every other container is protected

### Requirement: H7.2 Container fields
The pack SHALL return the container version, the total size field, the section A payload, the section B payload,
D and the body offset. Both sections are opaque bytes and are not decoded. All integers and tags are little-endian
u32.

Tests: `the_container_fields_equal_the_manifest`

#### Scenario: Layout
- **WHEN** a container is read
- **THEN** the marker is at 0x00, the version at 0x14, the total size field at 0x18, the section A tag 0xFFFF0002 at 0x1C, the length N at 0x20 and N payload bytes from 0x24; then the section B tag 0xFFFF0003, its length M and M payload bytes; then the data tag 0xFFFF0001 and D at 0x24+N+M+12; the body starts directly after D

#### Scenario: Marks
- **WHEN** the facts of the layout are read
- **THEN** the marker, the section order, the tags, the lengths and D are confirmed (source kind: analysis of the vendor software), and these are unconfirmed (source kind: analysis of vendor files): the version 2, the meaning of the total size field, the absence of a checksum and the absence of a trailer

#### Scenario: Fields
- **WHEN** a valid synthetic container is opened
- **THEN** the returned fields equal the values of its MANIFEST entry, and both sections are byte for byte

### Requirement: H7.3 Body decryption
For a protected container the pack SHALL decrypt the body with AES-128 in ECB mode with 4 rounds instead of 10,
with a fixed 16-byte key. The key SHALL be one named constant, `FIXED_KEY`, in the pack's code. No other tracked
file SHALL repeat its value.

Tests: `the_images_equal_the_clear_images_and_the_header_values_equal_the_manifest`,
`the_format_round_trips_a_container_made_with_the_constant`, `the_key_value_is_in_one_file_only`

#### Scenario: Cipher
- **WHEN** a body is decrypted
- **THEN** the standard S-box and the standard AES-128 key expansion are used, of which round keys 0 to 4 are used; the last round has no MixColumns; there is no IV and no padding; the state is column-major, with bytes in file order (confirmed; source kind: analysis of the vendor software)

#### Scenario: Both body lengths
- **WHEN** a protected container with D a multiple of 16 and one with D not a multiple of 16 are opened with the key of their MANIFEST entry
- **THEN** the first floor(D/16) blocks of 16 bytes are decrypted, the last D mod 16 bytes are clear text and are copied unchanged, and each image has D bytes and equals the clear image of the generator

#### Scenario: Key parameter
- **WHEN** a body is decoded
- **THEN** the decoding function takes the key as a parameter, and the `Format` implementation passes the constant

#### Scenario: One key
- **WHEN** the key is read
- **THEN** it is one key for all models, which is unconfirmed (source kind: analysis of vendor files)

#### Scenario: One copy of the key
- **WHEN** the tracked files are searched for the value of the constant
- **THEN** exactly one file holds it: the pack source file that defines the constant

### Requirement: H7.4 Cipher primitive
The cipher SHALL be code of the pack, with no new dependency. It SHALL take the round count and the key as
parameters. With 10 rounds it SHALL give the public FIPS-197 AES-128 example vector. With 4 rounds, decryption
SHALL be the inverse of encryption.

Tests: `the_cipher_gives_the_published_vector_and_inverts_with_four_rounds`, `the_pack_adds_no_cipher_dependency`,
`ten_rounds_give_the_published_vector` and `four_rounds_invert_for_synthetic_blocks_and_keys` in `src/file/cipher.rs`

#### Scenario: Published vector
- **WHEN** the FIPS-197 example plaintext is encrypted with its key and 10 rounds
- **THEN** the result is the published ciphertext, and decryption gives the plaintext back

#### Scenario: Four rounds
- **WHEN** synthetic blocks are encrypted with synthetic keys and 4 rounds and decrypted again
- **THEN** each block is the input

### Requirement: H7.5 Unknown input
The pack SHALL refuse a buffer that is none of the three kinds with the reason kind not known. This covers the
other input formats that the vendor software knows, and the compressed stream. The pack SHALL give no partial
result and SHALL NOT panic.

Tests: `unknown_empty_and_short_buffers_are_refused_without_a_panic`

#### Scenario: Unknown file
- **WHEN** a buffer has no marker and no RCDB at bytes 2 to 5
- **THEN** it is refused with the reason kind not known

#### Scenario: Empty and short buffers
- **WHEN** the buffer is empty or shorter than the marker
- **THEN** it is refused with a stated reason and the pack does not panic

### Requirement: H7.6 Damage
For a buffer that has the marker, the pack SHALL refuse damage with a distinct reason and SHALL NOT guess a result.
The damage cases are: a section tag that is wrong or not in its place (the order is 0xFFFF0002, 0xFFFF0003,
0xFFFF0001); a file too short for a header field, for a section, or for D body bytes.

Tests: `damage_and_other_refusals_give_the_reason_of_the_manifest`, `truncations_and_byte_flips_never_panic`

#### Scenario: Damaged files
- **WHEN** each synthetic damaged file is opened
- **THEN** it gives the damage reason of its MANIFEST entry and no image

#### Scenario: Random damage
- **WHEN** valid synthetic files are cut and have bytes flipped
- **THEN** the pack never panics

### Requirement: H7.7 Findings
The pack SHALL open an unusual but readable container, keep every byte and report a finding. A finding is not
damage. The findings are: a container version other than 2; a total size field that is not equal to the file size;
extra bytes after the body. The extra bytes are returned and kept.

Tests: `the_findings_equal_the_manifest_and_every_byte_is_kept`

#### Scenario: Version
- **WHEN** a container with version 3 is opened
- **THEN** it opens and reports the version finding

#### Scenario: Total size
- **WHEN** a container with a wrong total size field is opened
- **THEN** it opens and reports the size finding

#### Scenario: Extra bytes
- **WHEN** a container has bytes after the body
- **THEN** it opens, reports the extra-bytes finding, returns those bytes, and the image is the D body bytes

### Requirement: H7.8 Image check
After the kind is known and any decryption is done, the pack SHALL check the image, for all three kinds. Bytes 0
and 1 hold flags and a module count (unconfirmed; source kind: analysis of vendor files).

Tests: `a_synthetic_key_file_does_not_decrypt_with_the_constant_and_is_no_damage`,
`variants_are_refused_for_each_kind`

#### Scenario: Another key
- **WHEN** ASCII RCDB is not at image bytes 2 to 5 of the decrypted body of a protected container, for example when it was made for another key
- **THEN** it is refused with the reason that the body did not decrypt to an image, and not with a damage reason

#### Scenario: Other variant
- **WHEN** RCDB is in place and image bytes 0 and 1 are not 0x16 0x01
- **THEN** the file is refused with the reason image variant not known

### Requirement: H7.9 Header values
The pack SHALL return four values of the image header, all unconfirmed (source kind: analysis of vendor files),
each as its raw bytes and its text with the NUL padding removed. The rest of the header is opaque here: private
values belong to the capability `secret-data`, and the pack SHALL NOT return, decode or describe them.

Tests: `the_images_equal_the_clear_images_and_the_header_values_equal_the_manifest`,
`a_short_image_loses_only_the_display_name`, `a_non_ascii_model_code_opens_with_no_text`

#### Scenario: Values
- **WHEN** a valid synthetic file is opened
- **THEN** the model code at 0x0B (16 bytes of ASCII), the model string at 0x3C (28 bytes of ASCII, NUL padded), the firmware version at 0x6C (12 bytes of ASCII) and the display name at 0x322 (32 bytes of UTF-16LE, ended by NUL) equal the values of its MANIFEST entry

#### Scenario: Short image
- **WHEN** an image is too short for all the bytes of the display name
- **THEN** it opens and only the display name has no text

#### Scenario: Non-ASCII model code
- **WHEN** the model code has non-ASCII bytes
- **THEN** the file opens and the model code has no text

### Requirement: H7.10 Rebuild
Parse then build SHALL give the input bytes again for every valid kind and for files with findings. A protected
container is encrypted again with the same key.

Tests: `parse_then_build_gives_the_file_again`, `a_changed_image_length_updates_the_body_length_and_the_total_size_only`,
`a_changed_image_length_keeps_the_extra_bytes`, `a_total_size_too_small_for_a_shorter_image_has_its_own_reason`,
`a_bare_image_builds_as_itself`

#### Scenario: Round trip
- **WHEN** each valid file and each file with findings is parsed and built
- **THEN** the result equals the file byte for byte, and extra bytes after the body are kept

#### Scenario: Other length
- **WHEN** a parsed container is built with an image of another length
- **THEN** D is set to the new length, the total size field changes by the same difference (unconfirmed; source kind: analysis of vendor files), every other header byte is unchanged, and the result parses to the new image

### Requirement: H7.11 Format on buffers
The vendor-file part of the pack SHALL implement the kit's `Format` trait from the pinned kit commit. It SHALL do
no file, network or device I/O and works on byte buffers only. It SHALL NOT decode the directory or any table of the
image: the image is opaque apart from the header values of H7.9.

Tests: `the_format_reports_findings_as_notes_and_refuses_damage`, `the_vendor_file_module_does_no_io`

#### Scenario: Format
- **WHEN** the kit calls the `Format` implementation with a byte buffer
- **THEN** it detects and parses the file, reports the findings as notes and refuses damage with an error

#### Scenario: No I/O
- **WHEN** the source of the vendor-file module is read
- **THEN** it uses no file, network, process or device API
