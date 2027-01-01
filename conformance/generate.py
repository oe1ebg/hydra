#!/usr/bin/env python3
"""Make the synthetic vendor-file test files and their MANIFEST (capability vendor-file).

Only the Python standard library is used. The output is always the same. The cipher here is this generator's own
code: AES-128 with a round count as a parameter (the body of a protected container uses 4 rounds). Every key in this
script is a synthetic key; the generator holds no copy of the fixed key of the pack. Every image is generated.

    python3 conformance/generate.py [OUTPUT_DIRECTORY]       default: the directory of this script
"""
import hashlib
import json
import os
import struct
import sys

# ---- the cipher: AES-128 with 1 to 10 rounds, state column-major in file order, no MixColumns in the last round


def _build_sbox():
    sbox = [0] * 256
    p = q = 1
    while True:
        p = (p ^ ((p << 1) & 0xFF) ^ (0x1B if p & 0x80 else 0)) & 0xFF
        q ^= (q << 1) & 0xFF
        q ^= (q << 2) & 0xFF
        q ^= (q << 4) & 0xFF
        if q & 0x80:
            q ^= 0x09

        def rotl(v, n):
            return ((v << n) | (v >> (8 - n))) & 0xFF

        sbox[p] = q ^ rotl(q, 1) ^ rotl(q, 2) ^ rotl(q, 3) ^ rotl(q, 4) ^ 0x63
        if p == 1:
            break
    sbox[0] = 0x63
    return sbox


SBOX = _build_sbox()
RCON = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1B, 0x36]


def _xtime(a):
    return ((a << 1) & 0xFF) ^ (0x1B if a & 0x80 else 0)


def _gmul(a, b):
    r = 0
    while b:
        if b & 1:
            r ^= a
        a = _xtime(a)
        b >>= 1
    return r


def round_keys(key, rounds):
    assert len(key) == 16 and 1 <= rounds <= 10
    w = [list(key[4 * i:4 * i + 4]) for i in range(4)]
    for i in range(4, 4 * (rounds + 1)):
        t = list(w[i - 1])
        if i % 4 == 0:
            t = [SBOX[t[1]] ^ RCON[i // 4 - 1], SBOX[t[2]], SBOX[t[3]], SBOX[t[0]]]
        w.append([a ^ b for a, b in zip(w[i - 4], t)])
    return [bytes(sum(w[4 * r:4 * r + 4], [])) for r in range(rounds + 1)]


def encrypt_block(block, key, rounds):
    rk = round_keys(key, rounds)
    s = [a ^ b for a, b in zip(block, rk[0])]
    for r in range(1, rounds + 1):
        s = [SBOX[x] for x in s]
        s = [s[4 * ((c + row) % 4) + row] for c in range(4) for row in range(4)]
        if r != rounds:
            out = []
            for c in range(4):
                col = s[4 * c:4 * c + 4]
                m = [2, 3, 1, 1]
                for row in range(4):
                    v = 0
                    for j in range(4):
                        v ^= _gmul(col[j], m[(j - row) % 4])
                    out.append(v)
            s = out
        s = [a ^ b for a, b in zip(s, rk[r])]
    return bytes(s)


def encrypt_body(data, key, rounds=4):
    whole = len(data) // 16 * 16
    out = bytearray(data)
    for i in range(0, whole, 16):
        out[i:i + 16] = encrypt_block(data[i:i + 16], key, rounds)
    return bytes(out)


def _self_test():
    # the public example of FIPS-197, appendix B
    key = bytes.fromhex("2b7e151628aed2a6abf7158809cf4f3c")
    plain = bytes.fromhex("3243f6a8885a308d313198a2e0370734")
    assert encrypt_block(plain, key, 10).hex() == "3925841d02dc09fbdc118597196a0b32"


# ---- the files

MARKER = "HYTERARCDB".encode("utf-16-le")
TAG_A, TAG_B, TAG_DATA = 0xFFFF0002, 0xFFFF0003, 0xFFFF0001

KEY_1 = bytes((0x11 * i + 1) & 0xFF for i in range(16))
KEY_2 = bytes((0x07 * i + 0x40) & 0xFF for i in range(16))
KEY_3 = bytes((0x1D * i + 0x90) & 0xFF for i in range(16))


def pad(raw, n):
    assert len(raw) <= n
    return raw + b"\x00" * (n - len(raw))


def make_image(length, seed, variant=(0x16, 0x01), model_code=b"SYN-MODEL-A1", display="Synth Name"):
    assert length >= 0x80
    img = bytearray(((i * 131 + seed * 17 + (i >> 8) * 29) & 0xFF) for i in range(length))
    img[0], img[1] = variant
    img[2:6] = b"RCDB"
    img[0x0B:0x1B] = pad(model_code, 16)
    img[0x3C:0x58] = pad(b"Synthetic Test Radio %d" % seed, 28)
    img[0x6C:0x78] = pad(b"V0.%d.2-syn" % seed, 12)
    if length >= 0x322 + 32:
        img[0x322:0x342] = pad(display.encode("utf-16-le"), 32)
    return bytes(img)


def make_container(body, version=2, total=None, a=b"\x01\x02\x03\x04\x05\x06\x07", b=b"\x0a\x0b\x0c\x0d\x0e",
                   extra=b"", tags=(TAG_A, TAG_B, TAG_DATA)):
    out = bytearray(MARKER)
    out += struct.pack("<II", version, 0)
    out += struct.pack("<II", tags[0], len(a)) + a
    out += struct.pack("<II", tags[1], len(b)) + b
    out += struct.pack("<II", tags[2], len(body)) + body
    out += extra
    struct.pack_into("<I", out, 0x18, len(out) if total is None else total)
    return bytes(out)


def build():
    """Return (files, entries): files maps a name to bytes; entries are the MANIFEST records, in order."""
    files, entries = {}, []

    def text(v):
        return "-" if v is None else v

    def add(name, data, kind, desc, key=None, opens_with="key", image="-", expect="ok", findings="-", extra_len=0,
            fields=None, header=None):
        assert '"' not in desc and "\\" not in desc
        files[name] = data
        e = {
            "file": name,
            "sha256": hashlib.sha256(data).hexdigest(),
            "kind": kind,
            "key": key.hex() if key else "-",
            "opens_with": opens_with,
            "image": image,
            "expect": expect,
            "findings": findings,
            "extra_len": str(extra_len),
        }
        for k in ("version", "total_size", "section_a", "section_b", "body_length", "body_offset"):
            e[k] = (fields or {}).get(k, "-")
        for k in ("model_code", "model_string", "firmware_version", "display_name"):
            e[k] = (header or {}).get(k, "-")
        e["description"] = desc
        entries.append(e)

    def fields_of(data, a=b"\x01\x02\x03\x04\x05\x06\x07", b=b"\x0a\x0b\x0c\x0d\x0e", version=2):
        total = struct.unpack_from("<I", data, 0x18)[0]
        body_offset = 0x24 + len(a) + 8 + len(b) + 8
        return {
            "version": str(version), "total_size": str(total), "section_a": a.hex(), "section_b": b.hex(),
            "body_length": str(struct.unpack_from("<I", data, body_offset - 4)[0]), "body_offset": str(body_offset),
        }

    def header_of(img):
        h = {"model_code": img[0x0B:0x1B].rstrip(b"\x00").decode("ascii", "strict") if img[0x0B:0x1B].isascii()
             else "-",
             "model_string": img[0x3C:0x58].rstrip(b"\x00").decode("ascii"),
             "firmware_version": img[0x6C:0x78].rstrip(b"\x00").decode("ascii")}
        if len(img) >= 0x342:
            raw = img[0x322:0x342]
            units = [raw[i:i + 2] for i in range(0, 32, 2)]
            name = b""
            for u in units:
                if u == b"\x00\x00":
                    break
                name += u
            h["display_name"] = name.decode("utf-16-le")
        return h

    img_a = make_image(0x400, 1)
    img_b = make_image(1000, 2)
    img_short = make_image(0x200, 3)
    img_nonascii = make_image(0x400, 4, model_code=b"SYN-\xc3\xa9\xff-A1")
    img_variant = make_image(0x400, 5, variant=(0x17, 0x01))
    img_variant_b = make_image(0x400, 6, variant=(0x16, 0x02))
    img_other_key = make_image(0x400, 7)

    # bare images
    add("bare_valid.sample", img_a, "bare", "bare image, length a multiple of 16", header=header_of(img_a))
    add("bare_odd_length.sample", img_b, "bare", "bare image, length not a multiple of 16", header=header_of(img_b))
    add("bare_short_image.sample", img_short, "bare", "bare image too short for the display name",
        header=header_of(img_short))
    add("bare_non_ascii_model.sample", img_nonascii, "bare", "bare image, non-ASCII bytes in the model code",
        header=header_of(img_nonascii))
    add("bare_variant.sample", img_variant, "bare", "bare image, RCDB in place, byte 0 is 0x17",
        expect="refuse:variant_not_known")

    # plain factory containers
    plain = make_container(img_a)
    add("plain_valid.sample", plain, "plain", "plain factory container", image="bare_valid.sample",
        fields=fields_of(plain), header=header_of(img_a))
    # the same bytes under the second extension of a vendor file: the kind comes from the content, not the name
    add("plain_second_extension.rcdx", plain, "plain", "plain factory container under the second extension",
        image="bare_valid.sample", fields=fields_of(plain), header=header_of(img_a))
    add("plain_variant.sample", make_container(img_variant_b), "plain",
        "plain container, RCDB in place, byte 1 is 0x02", expect="refuse:variant_not_known")

    # protected containers
    prot = make_container(encrypt_body(img_a, KEY_1))
    add("protected_valid.sample", prot, "protected", "protected container, D a multiple of 16", key=KEY_1,
        image="bare_valid.sample", fields=fields_of(prot), header=header_of(img_a))
    prot_odd = make_container(encrypt_body(img_b, KEY_2))
    add("protected_odd_length.sample", prot_odd, "protected", "protected container, D not a multiple of 16",
        key=KEY_2, image="bare_odd_length.sample", fields=fields_of(prot_odd), header=header_of(img_b))
    add("protected_variant.sample", make_container(encrypt_body(img_variant, KEY_1)), "protected",
        "protected container, RCDB in place after decryption, byte 0 is 0x17", key=KEY_1,
        expect="refuse:variant_not_known")
    add("protected_other_key.sample", make_container(encrypt_body(img_other_key, KEY_3)), "protected",
        "protected container made with a synthetic key; opened with the key constant of the pack it does not decrypt",
        key=KEY_3, opens_with="constant", expect="refuse:not_decrypted")

    # findings
    v3 = make_container(img_a, version=3)
    add("finding_version.sample", v3, "plain", "plain container, version 3", image="bare_valid.sample",
        findings="version", fields=fields_of(v3, version=3), header=header_of(img_a))
    wt = make_container(img_a, total=0x1234)
    add("finding_total_size.sample", wt, "plain", "plain container, wrong total size field", image="bare_valid.sample",
        findings="total_size", fields=fields_of(wt), header=header_of(img_a))
    ex = make_container(img_a, extra=b"\xaa\xbb\xcc\xdd\xee\xff\x01\x02\x03", total=None)
    add("finding_extra_bytes.sample", ex, "plain", "plain container with 9 bytes after the body, total field right",
        image="bare_valid.sample", findings="extra_bytes", extra_len=9, fields=fields_of(ex),
        header=header_of(img_a))

    # damage (from a plain container)
    good = make_container(img_a)
    a_end = 0x24 + 7
    b_end = a_end + 8 + 5
    body_at = b_end + 8
    add("damage_header_short.sample", good[:0x1E], "container", "ends inside the fixed header",
        expect="refuse:header_too_short")
    add("damage_tag_a.sample", make_container(img_a, tags=(TAG_B, TAG_B, TAG_DATA)), "container",
        "section A tag is wrong", expect="refuse:wrong_tag")
    add("damage_tag_b.sample", make_container(img_a, tags=(TAG_A, TAG_DATA, TAG_DATA)), "container",
        "section B tag is not in its place", expect="refuse:wrong_tag")
    add("damage_tag_data.sample", make_container(img_a, tags=(TAG_A, TAG_B, TAG_B)), "container",
        "data tag is wrong", expect="refuse:wrong_tag")
    add("damage_section_a_short.sample", good[:0x24 + 3], "container", "ends inside the payload of section A",
        expect="refuse:section_too_short")
    add("damage_section_b_short.sample", good[:a_end + 8 + 2], "container", "ends inside the payload of section B",
        expect="refuse:section_too_short")
    add("damage_data_header_short.sample", good[:b_end + 3], "container", "ends inside the data tag and length",
        expect="refuse:header_too_short")
    add("damage_body_short.sample", good[:body_at + 100], "container", "ends inside the body",
        expect="refuse:body_too_short")

    # unknown
    unknown = bytes((i * 29 + 5) & 0x7F | 0x20 for i in range(64))
    assert unknown[2:6] != b"RCDB"
    add("unknown_file.sample", unknown, "none", "no marker and no RCDB at bytes 2 to 5",
        expect="refuse:kind_not_known")
    return files, entries


def manifest_text(entries):
    lines = [json.dumps(e, separators=(", ", ": "), sort_keys=False) for e in entries]
    return "[\n" + ",\n".join(lines) + "\n]\n"


def main():
    _self_test()
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    os.makedirs(out, exist_ok=True)
    files, entries = build()
    for name, data in files.items():
        with open(os.path.join(out, name), "wb") as f:
            f.write(data)
    with open(os.path.join(out, "MANIFEST.json"), "w", newline="\n") as f:
        f.write(manifest_text(entries))


if __name__ == "__main__":
    main()
