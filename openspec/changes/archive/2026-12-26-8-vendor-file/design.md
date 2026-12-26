## Context

The vendor software saves codeplugs as a container with an encrypted body. Some files hold a clear image in the
same container. The owner decided the layout facts, the cipher and the handling of unusual files on 2026-12-26.

## Decisions

1. **Own cipher code.** AES-128 with the round count as a parameter is about 150 lines. It gives the public
   FIPS-197 vector with 10 rounds. The vendor body uses 4 rounds. No dependency is added.
2. **One named key constant.** The fixed 16-byte key is `FIXED_KEY` in `packs/hytera/src/file/mod.rs`. No other
   tracked file repeats its value. A test counts the files that hold it. The decoding function takes the key as a
   parameter. The `Format` implementation passes the constant.
3. **The generator uses synthetic keys.** It has its own reduced-round cipher in Python and no copy of the
   fixed key. The MANIFEST names the synthetic key of each protected file.
4. **Findings are not damage.** A version other than 2, a total size field that does not match and extra bytes after
   the body open the file with a finding. The extra bytes are kept, so parse then build is exact.
5. **A wrong key is not damage.** A body that does not decrypt to an image gets its own reason, because a file
   made for another key looks the same.
6. **Kinds are told by content.** The marker, then the magic at image bytes 2 to 5 (body bytes for a container).
7. **Header values are four plain fields.** A value that is not valid text, or an image too short for it, gives
   no text and no refusal. A value needs all its bytes in the image.
8. **Rebuild.** The image length may change. D and the total size field change by the same difference.

## Rejected alternatives

- A cipher crate: a new dependency for a small and fixed use, and it does not take a round count.
- A key in the generator: a second copy of the value.
- Treating a wrong total size as damage: the file is readable and every byte is kept.

## Consequences

- The `Format` implementation of a protected container works only for the one fixed key. Another key needs
  the parameter function.
- The unconfirmed facts stay marked in the spec until a second radio or file confirms them.
