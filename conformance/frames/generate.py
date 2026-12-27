#!/usr/bin/env python3
"""Make the synthetic frame transcripts of the read path (capabilities frame-protocol and read-gate).

Only the Python standard library is used, and no pack code. The generator holds its own model of both frame
layers and computes both checksums itself. The output is always the same and holds no capture and no real data.

    python3 conformance/frames/generate.py [OUTPUT_DIRECTORY]      default: the directory of this script

The output is one file, transcripts.txt. Each line has four fields, separated by "|":

    kind | name | check | hex

kind is "request", "good" or "bad". For a "bad" line, check names the first check that the answer fails, in
the order outer, inner, opcode, status, exact length. Other lines have "-" there. hex is the whole outer packet.
The line "# step" before a group names the step the answers belong to (connect, query_model, query_string,
query_block, enter, prepare, block, leave); it is a comment for the reader and the tests read the name column.

Check names: outer-start, outer-version, outer-block, outer-source, outer-destination, outer-length,
outer-checksum, inner-type, inner-length, inner-checksum, inner-end, opcode, status, length, index.
"""
import os
import struct
import sys

HOST, RADIO = 0x20, 0x10


def outer_checksum(packet):
    """Sum of little-endian u16 words with bytes 10-11 as zero; odd length: last byte alone; fold; invert."""
    data = bytearray(packet)
    data[10:12] = b"\x00\x00"
    total = 0
    for i in range(0, len(data) - 1, 2):
        total += data[i] | (data[i + 1] << 8)
    if len(data) % 2:
        total += data[-1]
    while total >> 16:
        total = (total & 0xFFFF) + (total >> 16)
    return (~total) & 0xFFFF


def inner_checksum(opcode, payload):
    body = struct.pack("<HH", opcode, len(payload)) + bytes(payload)
    return ((~sum(body)) + 0x33) & 0xFF


def inner_frame(opcode, payload):
    return (b"\x02" + struct.pack("<HH", opcode, len(payload)) + bytes(payload)
            + bytes([inner_checksum(opcode, payload)]) + b"\x03")


def outer_packet(version, outer_opcode, src, dst, number, inner):
    length = 12 + len(inner)
    head = bytes([0x7E, version, 0x00, outer_opcode, src, dst]) + struct.pack(">HH", number, length) + b"\x00\x00"
    packet = bytearray(head + inner)
    packet[10:12] = struct.pack("<H", outer_checksum(packet))
    return bytes(packet)


def refresh_outer(packet):
    """Set the outer length and checksum so that only the inner layer differs from a good packet."""
    p = bytearray(packet)
    p[8:10] = struct.pack(">H", len(p))
    p[10:12] = struct.pack("<H", outer_checksum(p))
    return bytes(p)


def request(opcode, payload):
    return outer_packet(1, 0x00, HOST, RADIO, 0, inner_frame(opcode, payload))


def answer(opcode, payload, number=1):
    return outer_packet(4, 0x00, RADIO, HOST, number, inner_frame(opcode | 0x8000, payload))


def block_request(address, length):
    return request(0x01C7, bytes([0, 0, 0, 1, 0, 0]) + struct.pack("<IH", address, length))


def text72(index_or_kind, text, kind):
    """72-byte string answers: UTF-16LE text from offset 8, zero padded (synthetic text)."""
    body = bytearray(72)
    if kind == "kind":
        body[4] = index_or_kind
    else:
        body[0] = 0
        body[4:8] = struct.pack("<I", index_or_kind)
    t = text.encode("utf-16-le")
    body[8:8 + len(t)] = t
    return bytes(body)


def block_payload(address, data):
    return bytes([0]) + bytes([0, 0, 0, 1, 0, 0]) + struct.pack("<IH", address, len(data)) + bytes(data)


def synthetic_data(n, seed):
    return bytes((seed * 31 + i * 7 + 3) & 0xFF for i in range(n))


def build():
    lines = []

    def add(kind, name, hexbytes, check="-"):
        lines.append("%s|%s|%s|%s" % (kind, name, check, bytes(hexbytes).hex().upper()))

    # requests
    connect = outer_packet(0, 0xFE, HOST, RADIO, 0, b"")
    add("request", "connect", connect)
    add("request", "query_block", request(0x0205, b"\x00"))
    add("request", "query_model", request(0x0203, b"\x00"))
    for index in (0, 4, 9):
        add("request", "query_string_%d" % index, request(0x0201, bytes([index])))
    add("request", "enter", request(0x01C5, bytes(17)))
    add("request", "prepare", request(0x01D3, bytes(9)))
    add("request", "block_example", block_request(4660, 256))
    add("request", "block_first", block_request(0, 1500))
    add("request", "block_last", block_request(98500, 1500))
    add("request", "leave", request(0x01C6, b"\x00"))

    # good answers
    good = {}
    good["connect"] = outer_packet(4, 0xFD, RADIO, HOST, 1, b"")
    good["query_block"] = answer(0x0205, bytes(8) + synthetic_data(32, 1))
    good["query_model"] = answer(0x0203, text72(0, "SYNTH-MODEL", "kind"))
    good["query_string"] = answer(0x0201, text72(0, "SYNTH-STRING", "index"))
    for index in (4, 9):
        good["query_string_%d" % index] = answer(0x0201, text72(index, "SYNTH-STRING", "index"))
    good["enter"] = answer(0x01C5, bytes([0, 0]) + struct.pack("<H", 185) + synthetic_data(185, 2))
    good["enter_n7"] = answer(0x01C5, bytes([0, 0]) + struct.pack("<H", 7) + synthetic_data(7, 3))
    good["prepare"] = answer(0x01D3, bytes([0, 0]) + struct.pack("<II", 100000, 4500000))
    good["block"] = answer(0x01C7, block_payload(4660, synthetic_data(256, 4)))
    good["block_short"] = answer(0x01C7, block_payload(0, synthetic_data(16, 5)))
    good["leave"] = answer(0x01C6, b"\x00")
    for name, packet in good.items():
        add("good", name, packet)

    # error answers of the radio
    add("good", "status_error_enter", answer(0x01C5, b"\x02"))
    add("good", "status_error_enter_3", answer(0x01C5, b"\x03"))
    add("good", "status_error_block", answer(0x01C7, b"\x01"))
    add("good", "not_supported", outer_packet(4, 0x00, RADIO, HOST, 1, inner_frame(0xF001, b"")))

    # bad answers: one failed check each, the earlier checks pass
    base = good["block"]

    def bad(name, check, packet):
        add("bad", name, packet, check)

    def mut(packet, index, value):
        p = bytearray(packet)
        p[index] = value
        return bytes(p)

    bad("outer_start", "outer-start", refresh_outer(mut(base, 0, 0x7F)))
    bad("outer_version", "outer-version", refresh_outer(mut(base, 1, 1)))
    bad("outer_block", "outer-block", refresh_outer(mut(base, 2, 1)))
    bad("outer_source", "outer-source", refresh_outer(mut(base, 4, HOST)))
    bad("outer_destination", "outer-destination", refresh_outer(mut(base, 5, RADIO)))
    bad("outer_checksum", "outer-checksum", mut(base, 10, base[10] ^ 0x01))
    bad("outer_length_low", "outer-length", bytes(base[:8]) + struct.pack(">H", 11) + bytes(base[10:]))
    bad("outer_length_high", "outer-length", bytes(base[:8]) + struct.pack(">H", 1533) + bytes(base[10:]))
    inner_type = refresh_outer(mut(base, 12, 0x03))
    bad("inner_type", "inner-type", inner_type)
    bad("inner_end", "inner-end", refresh_outer(mut(base, len(base) - 1, 0x04)))
    bad("inner_checksum", "inner-checksum", refresh_outer(mut(base, len(base) - 2, base[-2] ^ 0x01)))
    bad("inner_length", "inner-length", refresh_outer(mut(base, 15, base[15] + 1)))
    bad("opcode", "opcode", answer(0x01C6, block_payload(4660, synthetic_data(256, 4))))
    bad("status", "status", answer(0x01C7, b"\x01" + block_payload(4660, synthetic_data(256, 4))[1:]))
    payload = block_payload(4660, synthetic_data(256, 4))
    bad("length_short", "length", answer(0x01C7, payload[:-1]))
    bad("length_long", "length", answer(0x01C7, payload + b"\x00"))
    echo = bytearray(payload)
    echo[8] ^= 0x01
    bad("echo_address", "length", answer(0x01C7, bytes(echo)))
    echo = bytearray(payload)
    echo[3] = 0x02
    bad("echo_selector", "length", answer(0x01C7, bytes(echo)))
    echo = bytearray(payload)
    echo[11] ^= 0x01
    bad("echo_length", "length", answer(0x01C7, bytes(echo)))
    bad("enter_n_disagrees", "length",
        answer(0x01C5, bytes([0, 0]) + struct.pack("<H", 186) + synthetic_data(185, 2)))
    # answers to the string query with index 4: the index of another query, then one wrong upper byte each
    for name, index in (("other", 0), ("byte5", 0x104), ("byte6", 0x10004), ("byte7", 0x1000004)):
        bad("query_string_4_" + name, "index", answer(0x0201, text72(index, "SYNTH-STRING", "index")))
    bad("leave_wrong_byte", "length", answer(0x01C6, b"\x00\x00"))
    for op in (0x10, 0xFC, 0xFB, 0xFA):
        bad("outer_opcode_%02X" % op, "outer-opcode", outer_packet(4, op, RADIO, HOST, 1, inner_frame(0x81C7, payload)))

    # two failures: the first in the order is reported
    bad("two_failures", "outer-version", refresh_outer(mut(mut(base, 1, 1), len(base) - 1, 0x04)))
    return "\n".join(lines) + "\n"


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    os.makedirs(out, exist_ok=True)
    example = block_request(4660, 256)
    assert example.hex().upper() == (
        "7E0100002010000000" "1F46B2" "02C7010C00" "000000010000" "34120000" "0001" "1603"
    ), example.hex()
    with open(os.path.join(out, "transcripts.txt"), "w", newline="\n") as f:
        f.write(build())


if __name__ == "__main__":
    main()
