#!/usr/bin/env python3
"""Make the synthetic image-directory test images and their MANIFEST (capability image-directory).

Only the Python standard library is used, and no pack code. The generator holds its own model of the directory
layout: it builds each image from a description (modules, nodes, records) and writes the values that a reader
must find into the MANIFEST. The output is always the same. Every image is generated and holds no real data.

    python3 conformance/directory/generate.py [OUTPUT_DIRECTORY]      default: the directory of this script

The MANIFEST has one flat JSON object of text values per line. The key "type" tells the line: image, module,
node or finding. A module line and a node line name their image in "file" and their place in "module_index" and
"node_index" (the order of the module table and of the node table). A value of "-" is none.
"""
import hashlib
import json
import os
import struct
import sys

HEADER = 0xC8
NODE_HEADER = 22
MODULE_HEADER = 20


def u16(v):
    return struct.pack("<H", v)


def u32(v):
    return struct.pack("<I", v)


def pattern(seed, n):
    """n bytes that are neither all 0x00 nor all 0xFF (n >= 2)."""
    out = bytes((seed * 37 + i * 11 + 1) & 0xFF for i in range(n))
    assert out != b"\x00" * n and out != b"\xff" * n
    return out


def rand_bytes(tag, n):
    """n deterministic bytes from SHA-256 blocks of the tag: no window of them repeats in an image."""
    out, c = b"", 0
    while len(out) < n:
        out += hashlib.sha256(("%s/%d" % (tag, c)).encode()).digest()
        c += 1
    return out[:n]


def node(nid, n, reclen, live=None, sub=False, hdr_id=None, fill=None, junk=False, raw06=0x20, raw0a=0x00A5A5A5,
         bits0=0, bits4=0, table=True, rnd=None, recs=None):
    """One node. live=None gives k = 0 (no record is live); else the live physical indices in logical order.
    The entry table has one slot per record, the live ones first; table=False leaves it out of the image. fill maps a physical index to 'zero', 'ff' or 'stale'. bits0 and bits4 are extra bits, without a
    name, of the u32 at +0x00 and of the u32 at +0x04. rnd is a text: the records are then SHA-256 bytes of it.
    recs maps a physical index to the bytes of that whole record."""
    return dict(rnd=rnd, recs=recs or {}, id=nid, n=n, reclen=reclen, live=live, sub=sub, hdr_id=nid if hdr_id is None else hdr_id,
                fill=fill or {}, junk=junk, raw06=raw06, raw0a=raw0a, bits0=bits0, bits4=bits4, table=table)


def build_node(nd):
    n, rl, live = nd["n"], nd["reclen"], nd["live"] or []
    k = len(live)
    records = []
    for i in range(n):
        kind = nd["fill"].get(i)
        if i in nd["recs"]:
            rec = nd["recs"][i]
            assert len(rec) == rl
        elif kind == "zero":
            rec = b"\x00" * rl
        elif kind == "ff":
            rec = b"\xff" * rl
        elif nd["rnd"] is not None:
            rec = rand_bytes("%s/%d/%d" % (nd["rnd"], nd["id"], i), rl)
        else:
            rec = pattern(nd["id"] + i * 5, rl)
        records.append(rec)
    data = b"".join(records)
    table = b""
    entry_off = NODE_HEADER + len(data)
    if nd["table"]:
        entries = [(i, i * rl) for i in live] + [(i, i * rl) for i in range(n) if i not in live]
        if nd["junk"]:
            entries = entries[:k] + [(0xBEEF - j, 0xDEAD0000 + j) for j in range(n - k)]
        table = b"".join(u16(i) + u32(o) for i, o in entries)
    head = bytearray(NODE_HEADER)
    head[4:8] = u32(k | nd["bits4"])
    head[6:10] = u32(nd["raw06"])
    head[10:14] = u32(nd["raw0a"])
    head[14:18] = u32(len(data))
    head[18:22] = u32(entry_off)
    # the header node id sits in the same bits as the table id; a different header id is set here
    head[0:4] = u32(nd["hdr_id"] | (n << 16) | ((1 << 31) if nd["sub"] else 0) | nd["bits0"])
    return bytes(head) + data + table, dict(records=records, k=k, entry_off=entry_off, table=table)


def build_image(mods, seed=1, wide=True, bit0=0, model=b"SYN-DIR-A1", string=b"Synthetic Directory Radio",
                rnd_header=False):
    """Return (image, layout). mods is a list of dicts: id, nodes, optional addr_order, optional
    alias (more node table entries, with new ids, that all point at node 0) and optional bits (extra bits of the
    module header dword 0)."""
    img = bytearray(((i * 131 + seed * 17 + (i >> 8) * 29) & 0xFF) for i in range(HEADER))
    if rnd_header:
        img = bytearray(rand_bytes("header/%d" % seed, HEADER))
    img[2:6] = b"RCDB"
    img[0x0B:0x1B] = model + b"\x00" * (16 - len(model))
    img[0x3C:0x58] = string + b"\x00" * (28 - len(string))
    img[0] = 0x10 | (len(mods) << 1) | bit0
    img[1] = 0x01 if wide else 0x00
    layout = []
    pos = HEADER
    for m in mods:
        nodes = m["nodes"]
        order = m.get("addr_order", list(range(len(nodes))))
        parts, cur = {}, 0
        for ni in order:
            blob, info = build_node(nodes[ni])
            parts[ni] = (cur, blob, info)
            cur += len(blob)
        data_len = cur
        table = b"".join(u16(nodes[ni]["id"]) + u32(parts[ni][0]) for ni in range(len(nodes)))
        alias = m.get("alias", 0)
        table += b"".join(u16(nodes[0]["id"] + 1 + j) + u32(parts[0][0]) for j in range(alias))
        count = len(nodes) + alias
        head = bytearray(MODULE_HEADER)
        head[0:4] = u32((m["id"] << 5) | 0x03 | (count << 16) | m.get("bits", 0))
        head[4:12] = bytes((m["id"] * 19 + j * 7 + 2) & 0xFF for j in range(8))
        head[12:16] = u32(data_len)
        head[16:20] = u32(MODULE_HEADER + data_len)
        body = bytes(head) + b"".join(parts[ni][1] for ni in order) + table
        lay = dict(id=m["id"], start=pos, data_len=data_len, raw_head=bytes(head[4:12]), count=count,
                   ntable=pos + MODULE_HEADER + data_len, nodes=[])
        for ni, nd in enumerate(nodes):
            rel, blob, info = parts[ni]
            start = pos + MODULE_HEADER + rel
            lay["nodes"].append(dict(nd=nd, start=start, data=start + NODE_HEADER, info=info,
                                     entry_pos=start + info["entry_off"], tentry=lay["ntable"] + 6 * ni))
        layout.append(lay)
        img += body
        pos += len(body)
    tpos = pos
    for lay in layout:
        img += bytes([lay["id"]]) + u32(lay["start"] - HEADER)
    img[0xC4:0xC8] = u32(tpos)
    for i, lay in enumerate(layout):
        lay["tentry"] = tpos + 5 * i
    return bytearray(img), dict(modules=layout, table_pos=tpos)


# ---- layouts and hidden ranges: the generator's own statement of the declared facts

# layout name: record lengths of nodes 38, 39, the contacts node, node 36 and node 35
ROWS = {
    "first_family": (120, 100, (704, 160), 40, 3598),
    "older_family": (96, 100, (42, 48), 40, 3598),
    "older_variant_a": (80, 76, (42, 48), 40, 3598),
    "older_variant_b": (84, 76, (42, 48), 40, 3598),
}
VARIANT_OF = {"older_variant_a": "older family", "older_variant_b": "older family"}

# The region tables of the request, row by row. Write them from the request only, never from the pack: a wrong class
# or status in the pack must show as a difference. A status is "confirmed" only where the request says that the
# content was checked; "place and length confirmed, content not seen" is unconfirmed.
WHOLE_ROWS = [
    ((8,), "password", "confirmed"),  # lock passwords
    ((114, 115), "key", "confirmed"),  # encryption key settings and keys
    ((135, 174, 563, 569, 576, 605), "key", "unconfirmed"),  # go with the keys; the meaning of each is unconfirmed
    ((265,), "identity", "unconfirmed"),  # a short text and what looks like a device address
    ((85,), "private", "unconfirmed"),  # network block of a repeater
    ((101, 102, 103), "private", "confirmed"),  # call logs
    ((104, 105, 107), "private", "confirmed"),  # stored text messages
    ((166, 167, 168, 169), "private", "unconfirmed"),  # values of one radio, meaning unknown
    # the owner's approval
    ((1,), "identity", "unconfirmed"),  # the identity block of the radio
    ((40,), "identity", "unconfirmed"),  # the radio id
    ((124,), "private", "unconfirmed"),  # telephone settings
    ((161,), "private", "unconfirmed"),  # a value that the radio makes at a reset
    # the owner's decision of 2026-12-27: they can hold copies of hidden values; node 508 in place of its span
    ((67, 91, 508, 521, 523), "private", "unconfirmed"),
]
WHOLE = {n: (cls, st) for ids, cls, st in WHOLE_ROWS for n in ids}
# node, offset, length, class, status, first family only
SPANS = [(1, 0x34, 176, "identity", "confirmed", False),  # private text with a copy of the serial number
         (1, 0x358, 32, "password", "confirmed", True), (1, 0x3C8, 32, "password", "confirmed", True),
         (84, 0x11, 3, "identity", "unconfirmed", False),  # the radio id (the owner's approval)
         (799, 0x10, 6, "identity", "confirmed", True)]  # a hardware address
HEADER_RANGE = (0x5C, 16, "identity", "confirmed")
# node: (record count, record length) of the synthetic nodes of the secret images
LISTED = {1: (1, 1024), 40: (1, 76), 84: (1, 32), 161: (1, 32), 174: (3, 52), 265: (2, 44), 508: (1, 80),
          563: (1, 176), 569: (2, 68), 576: (1, 80), 605: (1, 84), 799: (1, 24), 135: (1, 32)}
LISTED.update({n: (1, 16 + n % 7) for n in WHOLE if n not in LISTED})
PLANT = bytes.fromhex("c15a7e90b3d2f4a6e8091b2c3d4e5f60")


def deciding(row, tag, counts=(2, 2, 2, 1, 1), lens=None):
    n38, n39, (cn, cl), n36, n35 = lens or ROWS[row]
    c = counts
    return [node(38, c[0], n38, rnd=tag), node(39, c[1], n39, rnd=tag), node(cn, c[2], cl, rnd=tag),
            node(36, c[3], n36, rnd=tag), node(35, c[4], n35, sub=True, rnd=tag)]


def listed_nodes(tag, ids):
    return [node(i, LISTED[i][0], LISTED[i][1], rnd=tag) for i in ids]


def expected_ranges(layout_name, lay, img_len, dlen_over=None):
    """The hidden ranges of an image that the generator built: (place, module, node, position, length, class, status)."""
    out = [("header", "-", "-", HEADER_RANGE[0], HEADER_RANGE[1], HEADER_RANGE[2], HEADER_RANGE[3])]
    for m in lay["modules"]:
        for nl in m["nodes"]:
            nd, pos = nl["nd"], nl["data"]
            nid = nd["id"]
            ids = (nid, nd["hdr_id"])  # damage can hit one of the two ids, so each of them counts
            dlen = (dlen_over or {}).get(nid, nd["n"] * nd["reclen"])
            inside = min(dlen, max(0, img_len - pos))

            def add(off, ln, cls, st):
                ln = min(ln, max(0, inside - off))
                if ln > 0:
                    out.append(("node", str(m["id"]), str(nid), pos + off, ln, cls, st))

            whole = [i for i in WHOLE if i in ids]
            for i in whole:
                add(0, inside, *WHOLE[i])
            span_nodes = [sp for sp in SPANS if sp[0] in ids]
            if layout_name == "not_known" or ids[0] != ids[1]:
                if not whole and span_nodes:
                    add(0, inside, span_nodes[0][3], span_nodes[0][4])
                continue
            for _, off, ln, cls, st, first_only in span_nodes:
                if not first_only or layout_name == "first_family":  # add() cuts the span at the end of the data
                    add(off, ln, cls, st)
    return sorted(out, key=lambda r: (r[3], r[4], r[5], r[0], r[1], r[2]))


def layout_line(name, layout_name):
    fnd = {"not_known": "layout_not_known"}.get(layout_name, "layout_variant" if layout_name in VARIANT_OF else "-")
    return {"file": name, "type": "layout", "layout": layout_name, "finding": fnd,
            "family": VARIANT_OF.get(layout_name, "-")}


def range_lines(name, ranges):
    return [{"file": name, "type": "range", "place": p, "module": m, "node": n, "position": str(pos),
             "length": str(ln), "class": c, "status": st} for p, m, n, pos, ln, c, st in ranges]


# ---- the expected values

def classify(rec):
    return "empty" if rec == b"\x00" * len(rec) or rec == b"\xff" * len(rec) else "stale"


def idx_list(v):
    return ",".join(str(x) for x in v) if v else "-"


def expected_lines(name, layout, skip_modules=(), skip_nodes_of=(), skip_nodes=()):
    """Module and node lines for a consistent description. Indices are positions in the tables."""
    lines = []
    for mi, lay in enumerate(layout["modules"]):
        if mi in skip_modules:
            continue
        lines.append({"file": name, "type": "module", "module_index": str(mi), "id": str(lay["id"]),
                      "position": str(lay["start"]), "node_count": str(lay["count"]),
                      "node_data_len": str(lay["data_len"]), "raw_4_12": lay["raw_head"].hex()})
        if mi in skip_nodes_of:
            continue
        for ni, nl in enumerate(lay["nodes"]):
            if (mi, ni) in skip_nodes:
                continue
            nd, info = nl["nd"], nl["info"]
            n, rl, k = nd["n"], nd["reclen"], info["k"]
            recs = info["records"]
            live = list(nd["live"] or [])
            logical = [(j + 1, p) for j, p in enumerate(live)]
            content = [i for i in range(n) if i not in live and classify(recs[i]) == "stale"]
            # with k = 0 a record with content is unlisted, not stale
            stale, unlisted = (content, []) if k > 0 else ([], content)
            empty = [i for i in range(n) if i not in live and classify(recs[i]) == "empty"]
            slots = info["table"][6 * k:].hex()
            lines.append({
                "file": name, "type": "node", "module_index": str(mi), "node_index": str(ni),
                "module_id": str(lay["id"]), "table_id": str(nd["id"]), "header_id": str(nd["hdr_id"]),
                "record_count": str(n), "data_len": str(n * rl), "record_len": str(rl if n else "-"),
                "sub_nodes": "1" if nd["sub"] else "0", "live_count": str(k),
                "position": str(nl["start"]), "data_position": str(nl["data"]),
                "raw_06": "%08x" % nd["raw06"], "raw_0a": "%08x" % nd["raw0a"],
                "live": ",".join("%d:%d" % lp for lp in logical) if logical else "-",
                "stale": idx_list(stale), "unlisted": idx_list(unlisted), "empty": idx_list(empty), "slots_raw": slots or "-"})
    return lines


# ---- the images

def basic_modules():
    return [
        dict(id=1, nodes=[
            node(0x10, 4, 8, fill={2: "zero"}),
            node(0x11, 5, 12, live=[3, 0, 4], fill={1: "zero", 2: "ff"}),
            node(0x12, 3, 6, live=[0, 1, 2]),
        ]),
        dict(id=2, nodes=[
            node(0x20, 2, 10, live=[1]),
            node(0x21, 6, 4, live=[5, 4], fill={0: "ff", 3: "zero"}),
        ]),
    ]


def fault_modules():
    return [
        dict(id=1, nodes=[node(0x20, 3, 8), node(0x21, 4, 8, live=[2, 0])]),
        dict(id=2, nodes=[node(0x30, 2, 6), node(0x31, 3, 4, live=[1])]),
    ]


def put32(img, pos, v):
    img[pos:pos + 4] = u32(v)


def get32(img, pos):
    return struct.unpack_from("<I", img, pos)[0]


# ---- the tables of the first family: the generator's own statement of the field facts and of the expected output

REDACTED = {"redacted": True}
KINDS = {0: "digital", 1: "analog"}
NAME_SPEC = ("name", 32, "name", "confirmed", None, False)
# node: (offset of the name, name of the table)
SIMPLE = {38: (0, "digital_channels"), 39: (0, "analog_channels"), 704: (4, "contacts")}
# (name, offset, type, status, named values, closed)
Z36 = [("name", 0, "name", "confirmed", None, False), ("member_count", 0x20, "u16", "confirmed", None, False),
       ("cache_first_member", 0x22, "u16", "unconfirmed", None, False),
       ("cache_first_kind", 0x24, "u16", "unconfirmed", KINDS, True),
       ("cache_second_member", 0x26, "u16", "unconfirmed", {0: "none"}, False)]
Z35 = [("own_slot", 0, "u16", "unconfirmed", None, False), ("member_count", 4, "u16", "confirmed", None, False),
       ("data_bytes", 6, "u16", "unconfirmed", None, False), ("total_size", 10, "u16", "unconfirmed", None, False)]
ENTRY_START, ENTRY_WIDTH, LIST_LEN = 14, 4, 3598


def name_bytes(text):
    b = text.encode("utf-16-le") if isinstance(text, str) else text
    assert len(b) <= 32
    return b + b"\x00" * (32 - len(b))


def put(rec, off, data):
    rec = bytearray(rec)
    rec[off:off + len(data)] = data
    return bytes(rec)


def channel_rec(tag, nid, i, rl, name):
    return put(rand_bytes("%s/%d/%d" % (tag, nid, i), rl), 0, name_bytes(name))


def contact_rec(tag, i, name):
    return put(rand_bytes("%s/704/%d" % (tag, i), 160), 4, name_bytes(name))


def zone_rec(tag, i, name, count, c1, ck, c2):
    return put(put(put(put(put(rand_bytes("%s/36/%d" % (tag, i), 40), 0, name_bytes(name)), 0x20, u16(count)),
                       0x22, u16(c1)), 0x24, u16(ck)), 0x26, u16(c2))


def list_rec(tag, i, own, count, dbytes, total, entries):
    """entries: the 4-byte entries from the first one on, as (position, kind) pairs; entry e is at 14 + 4 (e - 1)."""
    rec = put(put(put(put(rand_bytes("%s/35/%d" % (tag, i), LIST_LEN), 0, u16(own)), 4, u16(count)), 6, u16(dbytes)),
              10, u16(total))
    for e, (p, k) in enumerate(entries):
        off = ENTRY_START + ENTRY_WIDTH * e
        if off + ENTRY_WIDTH <= LIST_LEN:
            rec = put(rec, off, u16(p) + u16(k))
    return rec


def member_entries(members, copies=None):
    """Member i (from 1) at entry 2i - 1, its copy at entry 2i. copies maps i to another pair."""
    out = []
    for i, m in enumerate(members, 1):
        out += [m, (copies or {}).get(i, m)]
    return out


def decode_name(b):
    units = [b[i] | (b[i + 1] << 8) for i in range(0, 32, 2)]
    end = units.index(0) if 0 in units else None
    use = units[:end] if end is not None else units
    after = b[2 * (end + 1):] if end is not None else b""
    marks, text, ok, j = [], "", True, 0
    while j < len(use):
        u = use[j]
        if 0xD800 <= u < 0xDC00 and j + 1 < len(use) and 0xDC00 <= use[j + 1] < 0xE000:
            c, j = 0x10000 + ((u - 0xD800) << 10) + (use[j + 1] - 0xDC00), j + 2
        elif 0xD800 <= u < 0xE000:
            marks.append("not_decoded")
            ok = False
            break
        else:
            c, j = u, j + 1
        if c < 0x20 or c == 0x7F or 0x80 <= c <= 0x9F:
            marks.append("control_character")
            ok = False
            break
        text += chr(c)
    f = {"value": text if ok else {"hex": b.hex()}}
    if any(after):
        f["after_terminator"] = after.hex()
        marks.append("bytes_after_terminator")
    if marks:
        f["marks"] = marks
    return f


def field_doc(spec, rec, hidden, offset=None):
    name, off, ty, status, values, closed = spec
    off = off if offset is None else offset
    width = 32 if ty == "name" else 2
    f = {"name": name, "offset": off, "length": width, "status": status}
    if off + width > len(rec):
        f["absent"] = True
        return f
    b = rec[off:off + width]
    if hidden:
        f["value"] = REDACTED
        return f
    if ty == "name":
        f.update(decode_name(b))
    else:
        n = b[0] | (b[1] << 8)
        f["value"] = n
        if values and n in values:
            f["label"] = values[n]
        elif closed:
            f["marks"] = ["not_known"]
    return f


# The fields of the request's tables, in the generator's own words: (name, offset, width, mask, type, how it is shown,
# named values, closed, status, also seen in vendor files). A mask of 0 means the whole number.
F38 = [
    ('receive_only', 0x21, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('power', 0x21, 1, 0x6, 'bits', ('plain',), {0: 'high', 1: 'middle', 2: 'low'}, True, 'confirmed', False),
    ('channel_spacing', 0x21, 1, 0x18, 'bits', ('plain',), {0: '6.25 kHz'}, True, 'confirmed', False),
    ('ip_transit', 0x21, 1, 0x20, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('ip_transit_slot', 0x21, 1, 0xC0, 'bits', ('plain',), {0: 'slot 1', 1: 'slot 2'}, True, 'confirmed', False),
    ('receive_frequency', 0x24, 4, 0x0, 'u32', ('freq',), {}, False, 'confirmed', True),
    ('transmit_frequency', 0x28, 4, 0x0, 'u32', ('freq',), {}, False, 'confirmed', True),
    ('transmit_admit', 0x2C, 1, 0x0, 'u8', ('plain',), {0: 'always', 1: 'channel free', 2: 'colour code free'}, True, 'confirmed', False),
    ('transmit_timeout', 0x2D, 1, 0x0, 'u8', ('timeout',), {}, False, 'confirmed', False),
    ('timeout_pre_alert', 0x2E, 1, 0x0, 'u8', ('range', 0, 10, 's'), {}, False, 'confirmed', False),
    ('timeout_rekey', 0x2F, 1, 0x0, 'u8', ('range', 0, 60, 's'), {}, False, 'confirmed', False),
    ('timeout_reset', 0x30, 1, 0x0, 'u8', ('range', 0, 255, 's'), {}, False, 'confirmed', False),
    ('colour_code', 0x31, 1, 0xF, 'bits', ('range', 0, 15, ''), {}, False, 'confirmed', False),
    ('private_call_confirmed', 0x31, 1, 0x10, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('priority_interrupt_encode', 0x31, 1, 0x20, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('priority_interrupt_decode', 0x31, 1, 0x40, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('priority_interrupt_reliable', 0x31, 1, 0x80, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('transmit_contact', 0x32, 2, 0x0, 'u16', ('contact',), {}, False, 'confirmed', True),
    ('receive_group', 0x34, 2, 0x0, 'u16', ('target',), {}, False, 'confirmed', True),
    ('emergency_system', 0x36, 1, 0x0, 'u8', ('target',), {}, False, 'confirmed', True),
    ('emergency_alarm_indication', 0x37, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('emergency_alarm_acknowledge', 0x37, 1, 0x2, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('emergency_call_indication', 0x37, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('option_board_encryption', 0x37, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('list', 0x38, 1, 0x0, 'u8', ('target',), {}, False, 'confirmed', True),
    ('auto_start_scan', 0x39, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('talk_around', 0x39, 1, 0x2, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('whisper', 0x39, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('beat_shift', 0x39, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('radio_registration', 0x39, 1, 0x10, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('ip_multi_site', 0x39, 1, 0x20, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('audio_in_remote_monitor', 0x39, 1, 0x80, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('duplex_flag', 0x39, 1, 0x40, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'unconfirmed', True),
    ('slot', 0x3A, 1, 0x3, 'bits', ('plain',), {0: 'slot 1', 1: 'slot 2', 2: 'pseudo trunk', 3: 'slot 1 and 2'}, True, 'confirmed', False),
    ('auto_start_roam', 0x3A, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('quick_location', 0x3A, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('vox', 0x3A, 1, 0x40, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('list_kind', 0x3A, 1, 0x30, 'bits', ('plain',), {0: 'none', 1: 'scan list', 2: 'roam list'}, True, 'confirmed', True),
    ('duplex_copy', 0x3B, 1, 0x0, 'u8', ('plain',), {0: 'off', 1: 'on'}, True, 'unconfirmed', True),
    ('encryption', 0x3C, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('encryption_type', 0x3C, 1, 0x2, 'bits', ('plain',), {0: 'basic', 1: 'full'}, True, 'confirmed', False),
    ('single_frequency_repeater', 0x3C, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('single_frequency_repeater_auto', 0x3C, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('single_frequency_repeater_mode', 0x3C, 1, 0x30, 'bits', ('plain',), {0: 'off', 1: 'single', 2: 'multiple'}, True, 'confirmed', False),
    ('encryption_random_key', 0x3C, 1, 0x40, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('encryption_multi_key_receive', 0x3C, 1, 0x80, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('location_revert_channel', 0x3E, 2, 0x0, 'u16', ('revert',), {}, False, 'unconfirmed', False),
    ('digital_ip_multi_site', 0x40, 1, 0x0, 'u8', ('plain',), {0: 'none', 1: 'slot 1', 2: 'slot 2', 3: 'slot 1 and 2'}, True, 'confirmed', False),
    ('in_call_transmit_admit', 0x41, 1, 0x0, 'u8', ('plain',), {0: 'always', 1: 'as transmit_admit', 2: 'priority interrupt', 3: 'colour code free'}, True, 'confirmed', False),
    ('phone_system', 0x42, 1, 0x0, 'u8', ('plain',), {0: 'none', 1: 'phone'}, True, 'unconfirmed', True),
    ('pseudo_trunk_transmit_slot', 0x43, 1, 0x3, 'bits', ('plain',), {0: 'none', 1: 'slot 1', 2: 'slot 2'}, True, 'confirmed', False),
    ('enhanced_channel_access', 0x43, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('direct_mode_two_slots', 0x43, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('per_channel_output', 0x43, 1, 0x40, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('memory_card', 0x43, 1, 0x80, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('timing_leader', 0x43, 1, 0x30, 'bits', ('plain',), {0: 'not eligible', 1: 'eligible', 2: 'preferred'}, True, 'confirmed', False),
    ('slot1_encryption', 0x44, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('slot1_encryption_type', 0x44, 1, 0x2, 'bits', ('plain',), {0: 'basic', 1: 'full'}, True, 'confirmed', False),
    ('slot1_multi_key_receive', 0x44, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('slot2_encryption', 0x46, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('slot2_encryption_type', 0x46, 1, 0x2, 'bits', ('plain',), {0: 'basic', 1: 'full'}, True, 'confirmed', False),
    ('slot2_multi_key_receive', 0x46, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('registration_revert_channel', 0x48, 2, 0x0, 'u16', ('revert',), {}, False, 'unconfirmed', False),
    ('rssi_threshold', 0x4A, 1, 0x0, 'u8', ('negative', 80, 124), {}, False, 'confirmed', False),
    ('access_protection', 0x4B, 1, 0x7, 'bits', ('plain',), {0: 'none', 1: 'signalling frame'}, True, 'confirmed', False),
    ('receive_encrypted_only', 0x4B, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('auto_talk_around', 0x4B, 1, 0x10, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('location_report_slot', 0x4B, 1, 0x60, 'bits', ('plain',), {0: 'none', 1: 'slot 1', 2: 'slot 2', 3: 'free slot'}, True, 'confirmed', False),
    ('battery_revert_channel', 0x4E, 2, 0x0, 'u16', ('revert',), {}, False, 'unconfirmed', False),
    ('mixed_receive', 0x50, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', True),
    ('mixed_receive_tone_kind', 0x50, 1, 0x6, 'bits', ('plain',), {0: 'CTCSS', 1: 'DCS', 2: 'DCS inverted', 3: 'none'}, True, 'unconfirmed', True),
    ('mixed_transmit_tone_kind', 0x50, 1, 0x18, 'bits', ('plain',), {0: 'CTCSS', 1: 'DCS', 2: 'DCS inverted', 3: 'none'}, True, 'unconfirmed', True),
    ('mixed_channel_spacing', 0x50, 1, 0x60, 'bits', ('plain',), {0: '12.5 kHz', 1: '20 kHz', 2: '25 kHz'}, True, 'confirmed', False),
    ('mixed_squelch_level', 0x50, 1, 0x80, 'bits', ('plain',), {0: 'normal', 1: 'tight'}, True, 'confirmed', False),
    ('mixed_receive_dcs', 0x52, 2, 0xFFF, 'u16', ('dcs',), {}, False, 'confirmed', True),
    ('mixed_tail_revert', 0x53, 1, 0x10, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('mixed_emphasis', 0x53, 1, 0x20, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('mixed_scrambler', 0x53, 1, 0x40, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('mixed_squelch_mode', 0x53, 1, 0x80, 'bits', ('plain',), {0: 'carrier', 1: 'tone'}, True, 'confirmed', False),
    ('mixed_receive_ctcss', 0x54, 2, 0x0, 'u16', ('ctcss',), {}, False, 'confirmed', True),
    ('mixed_auto_reset_mode', 0x56, 1, 0x0, 'u8', ('plain',), {0: 'off', 1: 'carrier override', 2: 'carrier independent'}, True, 'confirmed', False),
    ('mixed_auto_reset_time', 0x57, 1, 0x0, 'u8', ('range', 1, 255, 's'), {}, False, 'unconfirmed', False),
    ('mixed_tail_revert_angle', 0x58, 1, 0x1, 'bits', ('plain',), {0: '120 degrees', 1: '180 degrees'}, True, 'confirmed', False),
    ('mixed_compandor', 0x58, 1, 0x2, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('mixed_flat_audio', 0x58, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('mixed_transmit_mode', 0x58, 1, 0x8, 'bits', ('plain',), {0: 'digital', 1: 'analog'}, True, 'confirmed', False),
    ('mixed_transmit_admit', 0x59, 1, 0x0, 'u8', ('plain',), {0: 'always', 1: 'channel free', 2: 'tone correct', 3: 'tone not correct'}, True, 'confirmed', False),
    ('mixed_transmit_dcs', 0x5A, 2, 0xFFF, 'u16', ('dcs',), {}, False, 'confirmed', True),
    ('mixed_transmit_ctcss', 0x5C, 2, 0x0, 'u16', ('ctcss',), {}, False, 'confirmed', True),
    ('mixed_rssi_threshold', 0x5E, 1, 0x0, 'u8', ('negative', 80, 124), {}, False, 'unconfirmed', False),
    ('slot1_enhanced_data', 0x60, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('slot2_enhanced_data', 0x60, 1, 0x2, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('slot1_enhanced_data_compatible', 0x60, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('slot2_enhanced_data_compatible', 0x60, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('slot1_report_interval', 0x62, 2, 0x0, 'u16', ('range', 3, 1200, 's'), {}, False, 'confirmed', False),
    ('slot1_report_step', 0x64, 2, 0x0, 'u16', ('step', 120, 1860, 60, 'ms'), {}, False, 'confirmed', False),
    ('slot1_channel_load', 0x66, 1, 0x0, 'u8', ('oneof', [50, 67, 75, 80, 90], 'percent'), {}, False, 'confirmed', False),
    ('slot2_report_interval', 0x68, 2, 0x0, 'u16', ('range', 3, 1200, 's'), {}, False, 'confirmed', False),
    ('slot2_report_step', 0x6A, 2, 0x0, 'u16', ('step', 120, 1860, 60, 'ms'), {}, False, 'confirmed', False),
    ('slot2_channel_load', 0x6C, 1, 0x0, 'u8', ('oneof', [50, 67, 75, 80, 90], 'percent'), {}, False, 'confirmed', False),
    ('slot1_max_report_order', 0x70, 4, 0x0, 'u32', ('plain',), {}, False, 'confirmed', False),
    ('slot2_max_report_order', 0x74, 4, 0x0, 'u32', ('plain',), {}, False, 'confirmed', False),
]
F39 = [
    ('receive_only', 0x21, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('power', 0x21, 1, 0x6, 'bits', ('plain',), {0: 'high', 1: 'middle', 2: 'low'}, True, 'confirmed', False),
    ('channel_spacing', 0x21, 1, 0x18, 'bits', ('plain',), {0: '12.5 kHz', 1: '20 kHz', 2: '25 kHz'}, True, 'confirmed', False),
    ('receive_frequency', 0x24, 4, 0x0, 'u32', ('freq',), {}, False, 'confirmed', True),
    ('transmit_frequency', 0x28, 4, 0x0, 'u32', ('freq',), {}, False, 'confirmed', True),
    ('receive_tone', 0x2C, 2, 0x0, 'u16', ('atone',), {}, False, 'confirmed', True),
    ('transmit_tone', 0x2E, 2, 0x0, 'u16', ('atone',), {}, False, 'confirmed', True),
    ('receive_squelch', 0x30, 1, 0x0, 'u8', ('plain',), {0: 'carrier', 1: 'tone', 2: 'signalling', 3: 'tone and signalling', 4: 'tone or signalling'}, True, 'confirmed', False),
    ('monitor_squelch', 0x31, 1, 0x0, 'u8', ('plain',), {0: 'carrier', 1: 'tone', 2: 'open'}, True, 'confirmed', False),
    ('channel_change_squelch', 0x32, 1, 0x0, 'u8', ('plain',), {0: 'as receive', 1: 'as monitor'}, True, 'confirmed', False),
    ('forced_monitor', 0x33, 1, 0x0, 'u8', ('plain',), {0: 'off', 1: 'only when the channel is busy', 2: 'always'}, True, 'confirmed', False),
    ('squelch_level', 0x34, 1, 0x3, 'bits', ('plain',), {0: 'open', 1: 'normal', 2: 'tight'}, True, 'confirmed', False),
    ('transmit_admit', 0x35, 1, 0x0, 'u8', ('plain',), {0: 'always', 1: 'channel free', 2: 'tone correct', 3: 'tone not correct'}, True, 'confirmed', False),
    ('transmit_timeout', 0x36, 1, 0x0, 'u8', ('timeout',), {}, False, 'confirmed', False),
    ('timeout_pre_alert', 0x37, 1, 0x0, 'u8', ('range', 0, 10, 's'), {}, False, 'confirmed', False),
    ('timeout_rekey', 0x38, 1, 0x0, 'u8', ('range', 0, 60, 's'), {}, False, 'confirmed', False),
    ('timeout_reset', 0x39, 1, 0x0, 'u8', ('range', 0, 255, 's'), {}, False, 'confirmed', False),
    ('auto_reset_mode', 0x3A, 1, 0x0, 'u8', ('plain',), {0: 'off', 1: 'carrier override', 2: 'carrier independent', 3: 'manual override'}, True, 'confirmed', False),
    ('auto_reset_time', 0x3B, 1, 0x0, 'u8', ('range', 1, 255, 's'), {}, False, 'confirmed', False),
    ('call_answer_time', 0x3C, 1, 0x0, 'u8', ('range', 1, 255, 's'), {}, False, 'confirmed', False),
    ('signalling', 0x3D, 1, 0xF, 'bits', ('plain',), {0: 'none', 1: 'two-tone', 2: 'five-tone', 4: 'HDC1200'}, True, 'confirmed', False),
    ('receive_signalling_system', 0x3E, 1, 0x7, 'bits', ('plain',), {0: 'none'}, False, 'unconfirmed', True),
    ('transmit_signalling_system', 0x3E, 1, 0x38, 'bits', ('plain',), {0: 'none'}, False, 'unconfirmed', True),
    ('emergency_system_position', 0x3F, 1, 0x0, 'u8', ('plain',), {0: 'none'}, False, 'unconfirmed', True),
    ('emergency_alarm_indication', 0x40, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('emergency_alarm_acknowledge', 0x40, 1, 0x2, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('emergency_call_indication', 0x40, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('option_board_encryption', 0x40, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('scan_list', 0x41, 1, 0x0, 'u8', ('target',), {}, False, 'confirmed', True),
    ('auto_start_scan', 0x42, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('talk_around', 0x42, 1, 0x2, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('whisper', 0x42, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('beat_shift', 0x42, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('emphasis', 0x42, 1, 0x10, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('compandor', 0x42, 1, 0x20, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('scrambler', 0x42, 1, 0x40, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('duplex_flag', 0x42, 1, 0x80, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'unconfirmed', True),
    ('duplex_copy', 0x43, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'unconfirmed', True),
    ('tail_revert_angle', 0x43, 1, 0x2, 'bits', ('plain',), {0: '120 degrees', 1: '180 degrees'}, True, 'confirmed', False),
    ('flat_audio', 0x43, 1, 0x4, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('analog_speaker', 0x43, 1, 0x20, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('tone_required_for_data', 0x43, 1, 0x40, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('vox', 0x43, 1, 0x80, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('repeat_path', 0x44, 1, 0x0, 'u8', ('plain',), {0: 'repeater', 1: 'repeater base'}, True, 'confirmed', False),
    ('multiple_tones', 0x45, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('tail_revert', 0x45, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('per_channel_output', 0x45, 1, 0x10, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('carrier_sync', 0x45, 1, 0x20, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('ip_multi_site', 0x45, 1, 0x40, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('admit_not_used_in_auto_reset', 0x47, 1, 0x1, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'confirmed', False),
    ('phone_system', 0x48, 1, 0x0, 'u8', ('plain',), {0: 'none', 1: 'phone'}, True, 'unconfirmed', True),
    ('service_type', 0x49, 1, 0x0, 'u8', ('plain',), {0: 'service', 1: 'signal'}, True, 'confirmed', False),
    ('rssi_threshold', 0x4A, 1, 0x0, 'u8', ('negative', 80, 124), {}, False, 'confirmed', False),
    ('transmit_to_receive_delay', 0x4B, 1, 0x0, 'u8', ('range', 0, 50, 's'), {}, False, 'confirmed', False),
]
F704 = [
    ('previous', 0x00, 2, 0x0, 'u16', ('plain',), {}, False, 'unconfirmed', True),
    ('next', 0x02, 2, 0x0, 'u16', ('plain',), {}, False, 'unconfirmed', True),
    ('call_type', 0x24, 1, 0x0, 'u8', ('plain',), {0: 'private', 1: 'group', 2: 'all'}, True, 'confirmed', False),
    ('phone_number_present', 0x25, 1, 0x8, 'bits', ('plain',), {0: 'off', 1: 'on'}, True, 'unconfirmed', True),
    ('call_id', 0x28, 4, 0x0, 'u32', ('plain',), {}, False, 'confirmed', False),
    ('phone_number', 0x2F, 17, 0x0, 'phone', ('phone',), {}, False, 'unconfirmed', True),
]


NEW_FIELDS = {38: F38, 39: F39, 704: F704}
TONE_KINDS = ["none", "CTCSS", "DCS", "DCS inverted"]


def raw_number(mask, b):
    n = int.from_bytes(b[:4], "little")
    return n if not mask else (n & mask) >> ((mask & -mask).bit_length() - 1)


def own_bytes(mask, b):
    if not mask:
        return bytes(b)
    return bytes(x & ((mask >> (8 * min(i, 3))) & 0xFF) for i, x in enumerate(b))


def tenths(n):
    return "%d.%d" % (n // 10, n % 10)


def dcs_digits(n):
    ok = n <= 999 and n // 100 <= 7 and (n // 10) % 10 <= 7 and n % 10 <= 7
    return "%03d" % n if ok else None


def phone_used(first):
    return first if first <= 16 else 0


def decode_new(f, b):
    name, off, width, mask, ty, rep, values, closed, status, files = f
    kind = rep[0]
    if ty == "phone":
        length = b[0]
        digits = b[1:1 + phone_used(length)]
        if length <= 16 and all(d <= 9 for d in digits):
            return {"value": "".join(chr(48 + d) for d in digits)}
        return {"value": length, "marks": ["not_known"]}
    n = raw_number(mask, b)
    if kind == "plain":
        d = {"value": n}
        if n in values:
            d["label"] = values[n]
        elif closed:
            d["marks"] = ["not_known"]
        return d
    if kind in ("target", "contact"):
        if n == 0:
            return {"value": 0, "label": "none"}
        return {"value": n, "marks": ["target_not_decoded"]} if kind == "target" else {"value": n}
    if kind == "range":
        if rep[1] <= n <= rep[2]:
            return dict({"value": n}, **({"unit": rep[3]} if rep[3] else {}))
        return {"value": n, "marks": ["not_known"]}
    if kind == "timeout":
        if n == 0:
            return {"value": 0, "label": "no limit", "stored": 0}
        return {"value": n * 5, "unit": "s", "stored": n}
    if kind == "negative":
        if rep[1] <= n <= rep[2]:
            return {"value": -n, "unit": "dBm", "stored": n}
        return {"value": n, "stored": n, "marks": ["not_known"]}
    if kind == "step":
        if rep[1] <= n <= rep[2] and (n - rep[1]) % rep[3] == 0:
            return {"value": n, "unit": rep[4]}
        return {"value": n, "marks": ["not_known"]}
    if kind == "oneof":
        if n in rep[1]:
            return {"value": n, "unit": rep[2]}
        return {"value": n, "marks": ["not_known"]}
    if kind == "freq":
        return {"value": n, "unit": "Hz"}
    if kind == "atone":
        k, v = (n >> 14) & 3, n & 0x3FFF
        d = {"value": v, "label": TONE_KINDS[k]}
        if k == 0:
            d["text"] = "none"
        elif k == 1:
            d["unit"] = "0.1 Hz"
            d["text"] = "CTCSS %s Hz" % tenths(v)
        else:
            t = dcs_digits(v)
            if t is None:
                d["marks"] = ["not_known"]
            else:
                d["text"] = ("DCS %s" if k == 2 else "DCS inverted %s") % t
        return d
    if kind == "dcs":
        if n <= 0o777:
            return {"value": n, "text": "%03o" % n}
        return {"value": n, "marks": ["not_known"]}
    if kind == "ctcss":
        return {"value": n, "unit": "0.1 Hz", "text": "%s Hz" % tenths(n)}
    if kind == "revert":
        if n == 0:
            return {"value": 0, "label": "none"}
        if n == 0xFFFF:
            return {"value": n, "label": "this channel"}
        return {"value": n, "marks": ["not_resolved"]}
    raise AssertionError(kind)


def field_doc_new(f, rec, hidden):
    name, off, width, mask, ty, rep, values, closed, status, files = f
    d = {"name": name, "offset": off, "length": width, "status": status}
    if mask:
        d["mask"] = mask
    if off + width > len(rec):
        d["absent"] = True
        return d
    b = rec[off:off + width]
    if hidden:
        d["value"] = REDACTED
        return d
    d.update(decode_new(f, b))
    return d



def test_values(f):
    """The stored numbers that a sample gives a field: each listed value, the ends of each range and one past it."""
    name, off, width, mask, ty, rep, values, closed, status, files = f
    top = (1 << (bin(mask).count("1") if mask else 8 * width)) - 1
    k = rep[0]
    keep = lambda xs: [x for x in xs if 0 <= x <= top]
    if k == "plain":
        v = list(values)
        return keep(v + [max(v) + 1]) if v and closed else keep([0, 1, top])
    if k == "range":
        return keep([rep[1], rep[2], rep[2] + 1, rep[1] - 1])
    if k == "timeout":
        return keep([0, 1, 3, top])
    if k == "negative":
        return keep([rep[1], rep[2], rep[1] - 1, rep[2] + 1, 100])
    if k == "step":
        return keep([rep[1], rep[2], rep[2] + rep[3], rep[1] + 1, rep[1] + rep[3]])
    if k == "oneof":
        return keep(rep[1] + [0, rep[1][-1] + 1])
    if k == "freq":
        return [438500000, 0, 0xFFFFFFFF, 145000000]
    if k == "atone":
        return [(1 << 14) | 885, (2 << 14) | 754, (3 << 14) | 754, (2 << 14) | 758, (2 << 14) | 1000, 0, 0xFFFF,
                (1 << 14) | 670]
    if k == "dcs":
        return [0x039, 0x1FF, 0x200, 0xFFF, 0]
    if k == "ctcss":
        return [885, 0, 0xFFFF, 670]
    if k == "target":
        return [0, 3, 255 if top == 255 else 40000]
    if k == "revert":
        return [0, 0xFFFF, 5, 1]
    if k == "contact":
        return [0, 1, 3, 6, 7, 20, 2, 5]
    raise AssertionError(k)


def field_record(tag, nid, i, rl, name, vals):
    """A record of random bytes where every declared field holds its value from vals (a number, or for a phone number
    its 17 bytes) and the bits that no field holds stay random."""
    rec = bytearray(rand_bytes("%s/%d/%d" % (tag, nid, i), rl))
    for f in NEW_FIELDS[nid]:
        fname, off, width, mask, ty, rep, values, closed, status, files = f
        if ty == "phone":
            rec[off:off + width] = vals[fname]
            continue
        cover = mask or ((1 << (8 * width)) - 1)
        shift = (mask & -mask).bit_length() - 1 if mask else 0
        cur = int.from_bytes(rec[off:off + width], "little")
        cur = (cur & ~cover) | ((vals[fname] << shift) & cover)
        rec[off:off + width] = cur.to_bytes(width, "little")
    rec[(0 if nid != 704 else 4):(0 if nid != 704 else 4) + 32] = name_bytes(name)
    return bytes(rec)


def field_records(tag, nid, rl, count, names, special=None):
    """count records that give every field each of its test values in turn."""
    out = {}
    for i in range(count):
        vals = {}
        for f in NEW_FIELDS[nid]:
            if f[4] != "phone":
                tv = test_values(f)
                vals[f[0]] = tv[i % len(tv)]
        vals.update((special or {}).get(i, {}))
        out[i] = field_record(tag, nid, i, rl, names[i], vals)
    return out


def find_node(lay, nid):
    for m in lay["modules"]:
        for nl in m["nodes"]:
            if nl["nd"]["id"] == nid:
                return nl
    return None


def expected_tables(lay, hidden_nodes=(), reveal=False):
    def hid(nid):
        return nid in hidden_nodes and not reveal

    def node_info(nid):
        nl = find_node(lay, nid)
        return (nl["nd"]["live"] or [], nl["info"]["records"]) if nl else ([], [])

    def contact_target(slot):
        live, recs = node_info(704)
        phys = slot - 1
        if slot < 1 or phys not in live or phys >= len(recs):
            return None
        return {"table": "contacts", "position": live.index(phys) + 1, "index": phys,
                "name": field_doc(("name", 4, "name", "confirmed", None, False), recs[phys], hid(704))}

    def entry_fields(nid, off, rec):
        docs = [field_doc(("name", off, "name", "confirmed", None, False), rec, hid(nid))]
        for f in NEW_FIELDS[nid]:
            d = field_doc_new(f, rec, hid(nid))
            if f[5][0] == "contact" and "value" in d and d["value"] != REDACTED and d["value"] != 0:
                t = contact_target(d["value"])
                if t:
                    d["target"] = t
                else:
                    d["not_resolved"] = True
            docs.append(d)
        return docs

    out = {}
    for nid, (off, key) in SIMPLE.items():
        live, recs = node_info(nid)
        out[key] = [{"position": j, "index": p, "fields": entry_fields(nid, off, recs[p])}
                    for j, p in enumerate(live, 1) if p < len(recs)]
    live36, recs36 = node_info(36)
    live35, recs35 = node_info(35)
    zones = []
    for j, p in enumerate(live36, 1):
        if p >= len(recs36):
            continue
        rec = recs36[p]
        marks = []
        z = {"position": j, "index": p, "fields": [field_doc(s, rec, hid(36)) for s in Z36]}
        members = []
        if p >= len(recs35):
            marks.append("member_list_absent")
            z["member_list"] = {"link": "unconfirmed", "absent": True}
        else:
            lr = recs35[p]
            z["member_list"] = {"link": "unconfirmed", "index": p,
                                "fields": [field_doc(s, lr, hid(35)) for s in Z35]}
            count = rec[0x20] | (rec[0x21] << 8)
            fit = (((len(lr) - ENTRY_START) // ENTRY_WIDTH) + 1) // 2
            if count > fit:
                marks.append("count_exceeds_record")
            if (lr[4] | (lr[5] << 8)) != count:
                marks.append("member_count_differs")
            for i in range(1, min(count, fit) + 1):
                off = ENTRY_START + ENTRY_WIDTH * (2 * i - 2)
                copy = off + ENTRY_WIDTH
                pos = field_doc(("position", off, "u16", "confirmed", None, False), lr, False)
                kind = field_doc(("kind", off + 2, "u16", "confirmed", KINDS, True), lr, False)
                pv, kv = pos["value"], kind["value"]
                target = None
                if kv in KINDS and pv >= 1:
                    tnode, tkey = (38, "digital_channels") if kv == 0 else (39, "analog_channels")
                    tlive, trecs = node_info(tnode)
                    if pv <= len(tlive) and tlive[pv - 1] < len(trecs):
                        phys = tlive[pv - 1]
                        target = {"table": tkey, "position": pv, "index": phys,
                                  "name": field_doc(("name", 0, "name", "confirmed", None, False), trecs[phys],
                                                    hid(tnode))}
                if target:
                    pos["target"] = target
                else:
                    pos["not_resolved"] = True
                mm = []
                if lr[off:off + 4] != lr[copy:copy + 4]:
                    mm.append("copy_differs")
                members.append({"number": i, "entry_offset": off, "position": pos, "kind": kind, "marks": mm})
        z["members"] = members
        z["marks"] = marks
        zones.append(z)
    out["zones"] = zones
    return out


def tables_line(name, lay, hidden_nodes=(), reveal=False):
    t = expected_tables(lay, hidden_nodes, reveal)
    # the MANIFEST holds flat text values, so the compact JSON text (UTF-8) is written as hex
    text = json.dumps(t, separators=(",", ":"), sort_keys=True, ensure_ascii=False)
    return {"file": name, "type": "tables", "reveal": "1" if reveal else "0", "tables_hex": text.encode().hex()}


def build():
    files, lines = {}, []

    def add_image(name, img, desc, layout=None, status="ok", findings=(), mods_skip=(), nodes_of_skip=(),
                  nodes_skip=(), listed=None):
        assert '"' not in desc and "\\" not in desc
        data = bytes(img)
        files[name] = data
        head = {"file": name, "type": "image", "sha256": hashlib.sha256(data).hexdigest(), "status": status,
                "module_count": "-", "bit0": "-", "format_flag": "-", "table_position": "-", "listed": "-",
                "description": desc}
        if len(data) >= HEADER:
            head["module_count"] = str((data[0] >> 1) & 7)
            head["bit0"] = str(data[0] & 1)
            head["format_flag"] = str(data[1] & 1)
            head["table_position"] = str(get32(data, 0xC4))
        if layout is not None:
            # the number of nodes that a reader lists for each module that it lists
            head["listed"] = idx_list([m["count"] for m in layout["modules"]] if listed is None else listed)
        lines.append(head)
        for kind, mod, nid in findings:
            lines.append({"file": name, "type": "finding", "kind": kind, "module": mod, "node": nid})
        if layout is not None:
            lines.extend(expected_lines(name, layout, mods_skip, nodes_of_skip, nodes_skip))

    def ok(name, mods, desc, **kw):
        img, lay = build_image(mods, **kw)
        add_image(name, img, desc, lay)

    # consistent images
    ok("dir_basic.sample", basic_modules(), "two modules, k = 0 nodes and k > 0 nodes, stale and empty records, "
       "a blank record in a k = 0 node", seed=1)
    ok("dir_model_a.sample", basic_modules(), "the basic directory with one model text", seed=2,
       model=b"SYN-DIR-A1", string=b"Synthetic Directory Radio A")
    ok("dir_model_b.sample", basic_modules(), "the basic directory with another model text", seed=2,
       model=b"SYN-DIR-B2", string=b"Synthetic Directory Radio B")
    ok("dir_bit0.sample", basic_modules(), "bit 0 of byte 0 is set", seed=3, bit0=1)
    ok("dir_sub_node.sample", [dict(id=3, nodes=[node(0x40, 2, 16, sub=True), node(0x41, 2, 16)])],
       "a node with the sub-node flag set, N = 2", seed=4)
    ok("dir_header_id.sample", [dict(id=1, nodes=[node(0x50, 2, 8, hdr_id=0x51), node(0x52, 1, 8)])],
       "a node whose header node id differs from its table node id", seed=5)
    ok("dir_empty_node.sample", [dict(id=1, nodes=[node(0x60, 0, 8), node(0x61, 2, 8)])],
       "a node with N = 0 and L = 0", seed=6)
    ok("dir_same_id_two_modules.sample", [dict(id=1, nodes=[node(0x70, 3, 8, live=[1, 2]), node(0x71, 2, 8)]),
                                           dict(id=2, nodes=[node(0x70, 4, 14, live=[0]), node(0x72, 2, 8)])],
       "the same node id in two modules, with two record lengths", seed=7)
    ok("dir_reclen_a.sample", [dict(id=1, nodes=[node(0x80, 4, 6)])], "node 0x80 with record length 6", seed=8)
    ok("dir_reclen_b.sample", [dict(id=1, nodes=[node(0x80, 4, 22)])], "node 0x80 with record length 22", seed=8)
    ok("dir_slots_junk.sample", [dict(id=1, nodes=[node(0x90, 5, 8, live=[4, 1], junk=True)])],
       "entry slots after the first k hold arbitrary values", seed=9)
    ok("dir_out_of_order.sample", [dict(id=1, nodes=[node(0xA0, 2, 8), node(0xA1, 3, 8, live=[0]), node(0xA2, 1, 8)],
                                         addr_order=[2, 0, 1])],
       "the node table order differs from the address order", seed=10)
    ok("dir_live_order.sample", [dict(id=1, nodes=[node(0xB0, 4, 8, live=[3, 2, 1, 0])])],
       "live records in the reverse of the physical order", seed=11)
    same = {0: "zero", 2: "ff", 3: "zero"}
    ok("dir_k0_records.sample", [dict(id=1, nodes=[
        node(0xD0, 3, 8, fill={0: "zero", 1: "ff", 2: "zero"}), node(0xD1, 3, 8), node(0xD2, 4, 8, fill=same),
        node(0xD3, 3, 8, fill={1: "zero"}, junk=True)])],
       "k = 0 with full entry tables: blank records, records with content, both, and bad entries", seed=14)
    ok("dir_k0_same_bytes.sample", [dict(id=1, nodes=[node(0xD8, 4, 8, fill=same)])], "a node with k = 0", seed=15)
    ok("dir_k1_same_bytes.sample", [dict(id=1, nodes=[node(0xD8, 4, 8, live=[0], fill=same)])],
       "the same record bytes with k = 1; the live record is blank", seed=15)
    ok("dir_unnamed_bits.sample", [dict(id=1, bits=0xF800FF00 & ~(0x7FF << 16), nodes=[
        node(0xC0, 3, 8, live=[2, 0], bits0=0x7800F800, bits4=0xF800), node(0xC1, 2, 8, bits0=0x7800F800, bits4=0xF800)])],
       "every bit without a name is set beside the 11-bit fields", seed=13)

    # not an image, too short, narrow format
    img, lay = build_image(basic_modules(), seed=12)
    add_image("dir_narrow.sample", bytes(img[:1]) + b"\x00" + bytes(img[2:]), "format flag 0, narrow format",
              status="refuse:format_not_supported")
    bad = bytearray(img)
    bad[2:6] = b"RCDX"
    add_image("dir_no_magic.sample", bad, "no ASCII RCDB at bytes 2 to 5", status="refuse:not_an_image")
    add_image("dir_too_short.sample", img[:HEADER - 1], "shorter than 0xC8 bytes", status="refuse:too_short")

    # one image for each finding kind
    def fault(name, kind, desc, patch, module=None, node_id=None, skip_modules=(), skip_nodes_of=(), skip_nodes=(),
              findings=None, mods=None, listed=None):
        img, lay = build_image(mods or fault_modules(), seed=20)
        res = patch(img, lay)
        if res is not None:
            img = res
        f = findings if findings is not None else [(kind, "-" if module is None else str(module),
                                                    "-" if node_id is None else str(node_id))]
        add_image(name, img, desc, lay, findings=f, mods_skip=skip_modules, nodes_of_skip=skip_nodes_of,
                  nodes_skip=skip_nodes, listed=listed)

    def p_table_end(img, lay):
        return img + b"\xaa\xbb\xcc"

    fault("dir_fault_module_table_end.sample", "module_table_end", "the module table does not end at the image end",
          p_table_end)

    def p_table_outside(img, lay):
        return img[:-2]

    fault("dir_fault_module_table_outside.sample", "module_table_outside", "the module table is cut by 2 bytes",
          p_table_outside, skip_modules=(1,), listed=(2,))

    def p_module_outside(img, lay):
        img[lay["modules"][1]["tentry"] + 1:lay["modules"][1]["tentry"] + 5] = u32(len(img))

    fault("dir_fault_module_outside.sample", "module_outside_image", "a module starts outside the image",
          p_module_outside, module=2, skip_modules=(1,), listed=(2,))

    def p_ntable_outside(img, lay):
        put32(img, lay["modules"][1]["start"] + 16, 0x0F000000)

    fault("dir_fault_node_table_outside.sample", "node_table_outside", "a node table is outside the image",
          p_ntable_outside, module=2, skip_nodes_of=(1,), listed=(2, 0))

    def p_node_header_outside(img, lay):
        m = lay["modules"][0]
        put32(img, m["ntable"] + 6 + 2, 0x0F000000)

    fault("dir_fault_node_header_outside.sample", "node_header_outside", "a node header is outside the image",
          p_node_header_outside, module=1, node_id=0x21, skip_nodes=((0, 1),), listed=(1, 2))

    def p_node_outside_data(img, lay):
        m = lay["modules"][0]
        n1 = m["nodes"][1]
        m["data_len"] = n1["start"] - m["start"] - MODULE_HEADER + 10
        put32(img, m["start"] + 12, m["data_len"])

    fault("dir_fault_node_outside_module.sample", "node_outside_module_data",
          "a node starts too near the end of the node data of its module", p_node_outside_data, module=1,
          node_id=0x21)

    def p_data_outside(img, lay):
        nl = lay["modules"][1]["nodes"][1]
        put32(img, nl["start"] + 14, 3 * 20)
        put32(img, nl["entry_pos"] + 2, 20)

    fault("dir_fault_node_data_outside.sample", "node_data_outside_image",
          "the record data passes the image end: 2 of 3 records and a part of the third are inside",
          p_data_outside, module=2, node_id=0x31, skip_nodes=((1, 1),))

    def p_not_divisible(img, lay):
        nl = lay["modules"][1]["nodes"][0]
        put32(img, nl["start"] + 14, 13)

    fault("dir_fault_length_not_divisible.sample", "length_not_divisible", "L does not divide by N",
          p_not_divisible, module=2, node_id=0x30, skip_nodes=((1, 0),))

    def p_zero_count(img, lay):
        nl = lay["modules"][1]["nodes"][0]
        put32(img, nl["start"], 0x30)

    fault("dir_fault_zero_count_with_data.sample", "empty_count_with_data", "N = 0 with L above 0", p_zero_count,
          module=2, node_id=0x30, skip_nodes=((1, 0),))

    def p_mod_id(img, lay):
        m = lay["modules"][1]
        img[m["start"]] = (img[m["start"]] & 0x1F) | (5 << 5)

    fault("dir_fault_module_id_mismatch.sample", "module_id_mismatch",
          "the module id in the table differs from the module header", p_mod_id, module=2, skip_modules=(1,))

    def p_mod_dup(img, lay):
        m = lay["modules"][1]
        img[m["tentry"]] = 1
        img[m["start"]] = (img[m["start"]] & 0x1F) | (1 << 5)

    fault("dir_fault_module_id_duplicate.sample", "module_id_duplicate", "a module id occurs twice", p_mod_dup,
          module=1, skip_modules=(1,))

    def p_node_dup(img, lay):
        m = lay["modules"][0]
        img[m["ntable"] + 6:m["ntable"] + 8] = u16(0x20)

    fault("dir_fault_node_id_duplicate.sample", "node_id_duplicate", "a node id occurs twice in one module",
          p_node_dup, module=1, node_id=0x20, skip_nodes=((0, 1),))

    def p_k_big(img, lay):
        nl = lay["modules"][0]["nodes"][1]
        put32(img, nl["start"] + 4, 5)
        img[nl["start"] + 6:nl["start"] + 10] = u32(0x20)

    fault("dir_fault_live_count_exceeds.sample", "live_count_exceeds_records", "k is greater than N", p_k_big,
          module=1, node_id=0x21, skip_nodes=((0, 1),))

    def p_empty_k(img, lay):
        put32(img, lay["modules"][0]["nodes"][0]["start"] + 4, 5 | (0x20 << 16))

    fault("dir_fault_empty_node_live_count.sample", "live_count_exceeds_records", "N = 0 and L = 0, but k is 5",
          p_empty_k, module=1, node_id=0x60, skip_nodes=((0, 0),), mods=[dict(id=1, nodes=[node(0x60, 0, 8),
                                                                                          node(0x61, 2, 8)])])

    def limit_fault(name, desc, nd, alias):
        """Many node table entries point at one node: together they pass the record limit of the spec."""
        mods = [dict(id=1, nodes=[nd], alias=alias)]
        size = len(build_image(mods, seed=20)[0])
        left, over = 65536 + 2 * size, []
        for j in range(alias + 1):
            cost = NODE_HEADER + max(nd["n"], nd["n"] * nd["reclen"])
            if cost <= left:
                left -= cost
            else:
                over.append(("record_limit", "1", str(nd["id"] + j)))
        assert over
        fault(name, None, desc, lambda img, lay: None, findings=over, mods=mods, skip_nodes=((0, 0),))

    limit_fault("dir_fault_record_limit_empty.sample", "many nodes share the same records of zero length",
                node(0x100, 2047, 0, fill={i: "zero" for i in range(2047)}, table=False), 33)
    limit_fault("dir_fault_record_limit_overlap.sample", "many nodes share the same record bytes",
                node(0x100, 1, 2000, table=False), 35)

    def p_entry_outside(img, lay):
        nl = lay["modules"][1]["nodes"][1]
        put32(img, nl["start"] + 18, 0x0F000000)

    fault("dir_fault_entry_table_outside.sample", "entry_table_outside", "the entry table is outside the image",
          p_entry_outside, module=2, node_id=0x31, skip_nodes=((1, 1),))

    def p_k0_entry_outside(img, lay):
        put32(img, lay["modules"][0]["nodes"][0]["start"] + 18, 0x0F000000)

    fault("dir_fault_k0_entry_table_outside.sample", "entry_table_outside", "k = 0, the entry table is outside the image",
          p_k0_entry_outside, module=1, node_id=0x20, skip_nodes=((0, 0),))

    def p_entry_range(img, lay):
        nl = lay["modules"][0]["nodes"][1]
        img[nl["entry_pos"]:nl["entry_pos"] + 6] = u16(9) + u32(72)

    fault("dir_fault_entry_index_range.sample", "entry_index_out_of_range", "an entry index is not below N",
          p_entry_range, module=1, node_id=0x21, skip_nodes=((0, 1),))

    def p_entry_dup(img, lay):
        nl = lay["modules"][0]["nodes"][1]
        img[nl["entry_pos"] + 6:nl["entry_pos"] + 12] = u16(2) + u32(16)

    fault("dir_fault_entry_index_duplicate.sample", "entry_index_duplicate", "an entry index occurs twice",
          p_entry_dup, module=1, node_id=0x21, skip_nodes=((0, 1),))

    def p_entry_off(img, lay):
        nl = lay["modules"][0]["nodes"][1]
        img[nl["entry_pos"] + 2:nl["entry_pos"] + 6] = u32(17)

    fault("dir_fault_entry_offset.sample", "entry_offset_wrong", "an entry offset is not index x record length",
          p_entry_off, module=1, node_id=0x21, skip_nodes=((0, 1),))

    # layouts: one image for each row of the declarations, with nodes of the deciding kind only
    def layout_image(name, layout_name, desc, mods, **kw):
        img, lay = build_image(mods, rnd_header=True, **kw)
        add_image(name, img, desc, lay)
        lines.append(layout_line(name, layout_name))
        lines.extend(range_lines(name, expected_ranges(layout_name, lay, len(img))))
        return img, lay

    for i, row in enumerate(ROWS):
        layout_image("dir_layout_%s.sample" % row.replace("_family", "").replace("older_variant", "variant")
                     if row != "older_family" else "dir_layout_older.sample", row,
                     "the five deciding nodes of the layout " + row, [dict(id=1, nodes=deciding(row, row))], seed=30 + i)
    layout_image("dir_layout_first_alt.sample", "first_family",
                 "the first family with other model texts, record counts and a larger image",
                 [dict(id=1, nodes=deciding("first_family", "alt", counts=(3, 1, 4, 2, 2)) + [node(900, 6, 400, rnd="alt")])],
                 seed=40, model=b"SYN-DIR-C3", string=b"Synthetic Directory Radio C")
    layout_image("dir_layout_older_alt.sample", "older_family",
                 "the older family with other model texts, record counts and a larger image",
                 [dict(id=1, nodes=deciding("older_family", "alt", counts=(1, 3, 1, 2, 3)) + [node(901, 5, 300, rnd="alt")])],
                 seed=41, model=b"SYN-DIR-D4", string=b"Synthetic Directory Radio D")
    f38, f39, (_, _), f36, f35 = ROWS["first_family"]
    o38 = ROWS["older_family"][0]
    unknown = [
        ("dir_layout_unknown_length.sample", "one deciding length is changed",
         deciding("first_family", "u1", lens=(f38, f39 + 1, (704, 160), f36, f35))),
        ("dir_layout_unknown_absent.sample", "a deciding node is absent",
         [n for n in deciding("first_family", "u2") if n["id"] != 36]),
        ("dir_layout_unknown_both.sample", "node 704 and node 42 are both present",
         deciding("first_family", "u3") + [node(42, 2, 48, rnd="u3")]),
        ("dir_layout_unknown_mixed.sample", "lengths from two rows",
         deciding("first_family", "u4", lens=(o38, f39, (704, 160), f36, f35))),
        ("dir_layout_unknown_no_length.sample", "node 38 has no record length (N = 0)",
         [node(38, 0, 8)] + deciding("first_family", "u5")[1:]),
        ("dir_layout_unknown_node_35.sample", "the record length of node 35 is changed",
         deciding("first_family", "u6", lens=(f38, f39, (704, 160), f36, f35 - 2))),
        ("dir_layout_unknown_empty_42.sample", "the first family beside an empty node 42 (N = 0)",
         deciding("first_family", "u7") + [node(42, 0, 48)]),
        ("dir_layout_unknown_empty_704.sample", "the older family beside an empty node 704 (N = 0), with node 799",
         deciding("older_family", "u8") + [node(704, 0, 160), node(799, 1, 24, rnd="u8")]),
    ]
    for i, (name, desc, nodes) in enumerate(unknown):
        layout_image(name, "not_known", desc, [dict(id=1, nodes=nodes)], seed=50 + i)

    # a directory finding does not stop the layout decision
    img, lay = build_image([dict(id=1, nodes=deciding("first_family", "f1"))], seed=60, rnd_header=True)
    put32(img, lay["modules"][0]["nodes"][0]["start"] + 4, 5)
    add_image("dir_fault_layout_with_finding.sample", img,
              "k is greater than N in node 38, and the layout is still the first family", lay,
              findings=[("live_count_exceeds_records", "1", "38")], nodes_skip=((0, 0),))
    lines.append(layout_line("dir_fault_layout_with_finding.sample", "first_family"))
    lines.extend(range_lines("dir_fault_layout_with_finding.sample",
                             expected_ranges("first_family", lay, len(img))))

    # hidden ranges
    every = sorted(LISTED)
    older_ids = [i for i in every if i not in (605, 265)]
    layout_image("dir_secret_all_first.sample", "first_family",
                 "the first family with every kind of hidden region present",
                 [dict(id=1, nodes=deciding("first_family", "s1") + listed_nodes("s1", every))], seed=70)
    layout_image("dir_secret_all_older.sample", "older_family",
                 "the older family with bytes at the first family's password offsets of node 1, and with node 799",
                 [dict(id=1, nodes=deciding("older_family", "s2") + listed_nodes("s2", older_ids))], seed=71)
    layout_image("dir_secret_absent.sample", "first_family", "the first family with none of the listed nodes",
                 [dict(id=1, nodes=deciding("first_family", "s3"))], seed=72)
    short = {1: (1, 0x100), 508: (1, 0x30), 799: (1, 0x13), 84: (1, 0x13)}
    layout_image("dir_secret_short.sample", "first_family",
                 "the first family with nodes that end inside a span or before it",
                 [dict(id=1, nodes=deciding("first_family", "s4") +
                       [node(i, short[i][0], short[i][1], rnd="s4") for i in sorted(short)])], seed=73)
    layout_image("dir_secret_unknown.sample", "not_known",
                 "a layout that is not known, with the nodes that hold a span and node 40",
                 [dict(id=1, nodes=[node(38, 2, 119, rnd="s5")] + listed_nodes("s5", [1, 40, 84, 161, 508, 799]))],
                 seed=74)

    for i, v in enumerate(("a", "b")):
        layout_image("dir_secret_variant_%s.sample" % v, "older_variant_" + v,
                     "the older variant %s with the nodes that hold a span" % v.upper(),
                     [dict(id=1, nodes=deciding("older_variant_" + v, "s8" + v) +
                           listed_nodes("s8" + v, [1, 84, 508, 799]))], seed=77 + i)
    layout_image("dir_secret_id_mismatch.sample", "first_family",
                 "listed nodes whose node table id or node header id is damaged",
                 [dict(id=1, nodes=deciding("first_family", "s9") + [
                     node(700, 2, 40, hdr_id=115, rnd="s9"), node(161, 1, 32, hdr_id=701, rnd="s9"),
                     node(702, 1, 32, hdr_id=84, rnd="s9"), node(508, 1, 80, hdr_id=703, rnd="s9"),
                     node(705, 1, 24, hdr_id=706, rnd="s9")])], seed=79)

    # cut data of a listed node: the range covers only the bytes inside the image
    img, lay = build_image([dict(id=1, nodes=deciding("first_family", "s6") + listed_nodes("s6", [135, 1, 508]))],
                           seed=75, rnd_header=True)
    cut_node = lay["modules"][0]["nodes"][5]
    assert cut_node["nd"]["id"] == 135
    put32(img, cut_node["start"] + 14, 0x7FFFF0)
    add_image("dir_fault_secret_cut.sample", img, "the record data of node 135 passes the image end", lay,
              findings=[("node_data_outside_image", "1", "135")], nodes_skip=((0, 5),))
    lines.append(layout_line("dir_fault_secret_cut.sample", "first_family"))
    lines.extend(range_lines("dir_fault_secret_cut.sample",
                             expected_ranges("first_family", lay, len(img), {135: 0x7FFFF0})))

    # a known pattern in regions with no declared meaning: header gaps and record bytes of a node outside the lists
    img, lay = build_image([dict(id=1, nodes=deciding("first_family", "s7") + [node(700, 3, 48, rnd="s7")] +
                                 listed_nodes("s7", [1, 135, 508]))], seed=76, rnd_header=True)
    n700 = lay["modules"][0]["nodes"][5]
    assert n700["nd"]["id"] == 700
    places = [0x20, 0x80, n700["data"] + 48 + 8]
    for at in places:
        img[at:at + len(PLANT)] = PLANT
    add_image("dir_secret_planted.sample", img, "a known pattern in regions with no declared meaning", lay)
    lines.append(layout_line("dir_secret_planted.sample", "first_family"))
    lines.extend(range_lines("dir_secret_planted.sample", expected_ranges("first_family", lay, len(img))))
    lines.append({"file": "dir_secret_planted.sample", "type": "planted", "pattern": PLANT.hex(),
                  "positions": ",".join(str(p) for p in places)})

    # the tables of the first family: one image for each group of cases. The records are built from descriptions
    # (names, counts, members) on top of SHA-256 filler bytes, so every byte is synthetic.
    def table_nodes(tag, n38, n39, n704, n36, n35, hdr38=None):
        return [node(38, len(n38["recs"]), 120, live=n38["live"], recs=n38["recs"], rnd=tag, hdr_id=hdr38),
                node(39, len(n39["recs"]), 100, live=n39["live"], recs=n39["recs"], rnd=tag),
                node(704, len(n704["recs"]), 160, live=n704["live"], recs=n704["recs"], rnd=tag),
                node(36, len(n36["recs"]), 40, live=n36["live"], recs=n36["recs"], rnd=tag),
                node(35, len(n35), 3598, sub=True, recs=dict(enumerate(n35)), rnd=tag)]

    def table_image(name, desc, nodes, seed, hidden=(), reveal_too=False):
        img, lay = layout_image(name, "first_family", desc, [dict(id=1, nodes=nodes)], seed=seed)
        lines.append(tables_line(name, lay, hidden))
        if reveal_too:
            lines.append(tables_line(name, lay, hidden, reveal=True))

    t = "t1"
    t1_nodes = table_nodes(
            t,
            dict(live=[2, 0, 3], recs={0: channel_rec(t, 38, 0, 120, "Simplex 1"),
                                       1: channel_rec(t, 38, 1, 120, "Stale Digital"),
                                       2: channel_rec(t, 38, 2, 120, "ABCDEFGHIJKLMNOP"),
                                       3: channel_rec(t, 38, 3, 120, "Z\u00fcrich S\u00fcd")}),
            dict(live=[1, 0], recs={0: channel_rec(t, 39, 0, 100, "Analog Calling"),
                                    1: channel_rec(t, 39, 1, 100, "Weather"),
                                    2: channel_rec(t, 39, 2, 100, "Stale Analog")}),
            dict(live=[2, 0], recs={0: put(contact_rec(t, 0, "Contact One"), 4 + 24, b"\x41\x00"),
                                    1: contact_rec(t, 1, "Stale Contact"),
                                    2: contact_rec(t, 2, "\u00dcn\u00efcode Kontakt")}),
            dict(live=[1, 0], recs={0: zone_rec(t, 0, "Zone East", 2, 11, 1, 12),
                                    1: zone_rec(t, 1, "Zone West", 3, 21, 0, 0),
                                    2: zone_rec(t, 2, "Stale Zone", 1, 31, 0, 0)}),
            [list_rec(t, 0, 1, 2, 0x1234, 0x0A0B, member_entries([(1, 1), (1, 0)])),
             list_rec(t, 1, 2, 3, 0x2345, 0x0B0C, member_entries([(2, 0), (1, 0), (3, 0)])),
             list_rec(t, 2, 3, 1, 0x3456, 0x0C0D, member_entries([(1, 0)]))])
    table_image(
        "dir_tables_basic.sample",
        "every declared field at a distinct value; live records out of physical order; stale records with content",
        t1_nodes, seed=100)

    t = "t2"
    live_chan = dict(live=[0, 1], recs={0: channel_rec(t, 38, 0, 120, "Digital A"), 1: channel_rec(t, 38, 1, 120, "Digital B")})
    zones = [
        ("No Members", 0, 0, member_entries([]), None),
        ("Full Zone", 448, 448, member_entries([(1, i % 2) for i in range(448)]), None),
        ("Too Many", 1000, 1000, member_entries([(1, i % 2) for i in range(448)]), None),
        ("Counts Differ", 2, 3, member_entries([(1, 0), (1, 1), (1, 0)]), None),
        ("Copy Differs", 2, 2, member_entries([(1, 0), (1, 1)]), {2: (2, 1)}),
    ]
    n36 = dict(live=list(range(5)), recs={i: zone_rec(t, i, z[0], z[1], 40 + i, i % 2, 50 + i)
                                          for i, z in enumerate(zones)})
    n35 = []
    for i, (zname, zc, lc, ents, cop) in enumerate(zones):
        if cop:
            ents = member_entries([(1, 0), (1, 1)], copies=cop)
        n35.append(list_rec(t, i, i + 1, lc, 100 + i, 200 + i, ents))
    table_image(
        "dir_tables_edges.sample",
        "zones with no member, with 448 members, with a count larger than the record, with differing counts and "
        "with a differing copy; contacts with k = 0",
        table_nodes(t, live_chan,
                    dict(live=[0], recs={0: channel_rec(t, 39, 0, 100, "Analog A"), 1: channel_rec(t, 39, 1, 100, "Analog B")}),
                    dict(live=None, recs={0: contact_rec(t, 0, "Unlisted One"), 1: contact_rec(t, 1, "Unlisted Two")}),
                    n36, n35),
        seed=101)

    t = "t3"
    table_image(
        "dir_tables_gap.sample",
        "a zone whose physical index has no record in the member lists",
        table_nodes(t, dict(live=[0], recs={0: channel_rec(t, 38, 0, 120, "Digital A"), 1: channel_rec(t, 38, 1, 120, "Digital B")}),
                    dict(live=[0], recs={0: channel_rec(t, 39, 0, 100, "Analog A")}),
                    dict(live=[0], recs={0: contact_rec(t, 0, "Contact A")}),
                    dict(live=[2, 0], recs={0: zone_rec(t, 0, "Has List", 1, 1, 0, 0),
                                            1: zone_rec(t, 1, "Other", 1, 1, 0, 0),
                                            2: zone_rec(t, 2, "Lost List", 1, 1, 0, 0)}),
                    [list_rec(t, 0, 1, 1, 10, 20, member_entries([(1, 0)])),
                     list_rec(t, 1, 2, 1, 11, 21, member_entries([(1, 0)]))]),
        seed=102)

    t = "t4"
    t4_nodes = table_nodes(
            t,
            dict(live=[0, 1], recs={0: put(channel_rec(t, 38, 0, 120, "Bad"), 6, b"\x00\xd8"),
                                    1: put(channel_rec(t, 38, 1, 120, "Tab"), 6, b"\x07\x00"),
                                    2: channel_rec(t, 38, 2, 120, "Stale Slot")}),
            dict(live=[0, 1], recs={0: channel_rec(t, 39, 0, 100, "Analog A"),
                                    1: put(channel_rec(t, 39, 1, 100, "Next"), 8, b"\x85\x00")}),
            dict(live=[0, 1], recs={0: contact_rec(t, 0, "Contact A"), 1: contact_rec(t, 1, "Contact B")}),
            dict(live=[0, 1, 2, 3], recs={0: zone_rec(t, 0, "Odd Values", 4, 7, 2, 7),
                                          1: zone_rec(t, 1, "Kind FFFF", 1, 0, 0xFFFF, 0),
                                          2: put(zone_rec(t, 2, "Zone", 1, 1, 0, 0), 8, b"\x1f\x00"),
                                          3: put(zone_rec(t, 3, "Low", 0, 1, 0, 0), 4, b"\x00\xdc")}),
            [list_rec(t, 0, 1, 4, 1, 2, member_entries([(0, 0), (3, 0), (1, 2), (1, 1)])),
             list_rec(t, 1, 2, 1, 3, 4, member_entries([(2, 1)])),
             list_rec(t, 2, 3, 1, 5, 6, member_entries([(1, 0)])),
             list_rec(t, 3, 4, 0, 7, 8, member_entries([]))])
    table_image(
        "dir_tables_values.sample",
        "names that do not decode, a control character, values outside their lists and references that do not resolve",
        t4_nodes, seed=103)

    t = "t5"
    t5_nodes = table_nodes(
            t,
            dict(live=[1, 0], recs={0: channel_rec(t, 38, 0, 120, "Alpha Hidden Net"), 1: channel_rec(t, 38, 1, 120, "Bravo Quiet Link")}),
            dict(live=[0], recs={0: channel_rec(t, 39, 0, 100, "Open Analog")}),
            dict(live=[0], recs={0: contact_rec(t, 0, "Open Contact")}),
            dict(live=[0], recs={0: zone_rec(t, 0, "Mixed Zone", 3, 1, 0, 0)}),
            [list_rec(t, 0, 1, 3, 1, 2, member_entries([(1, 0), (2, 0), (1, 1)]))], hdr38=115)
    table_image(
        "dir_tables_hidden.sample",
        "node 38 is hidden as a whole: its node header id is a listed id",
        t5_nodes, seed=104, hidden=(38,), reveal_too=True)

    # images for the file command: the file reader accepts the image variant of three modules only, so each image
    # has two more small modules. Their node ids are not listed.
    def padded(mods):
        return mods + [dict(id=2, nodes=[node(0x7A0, 2, 24, rnd="pad")]), dict(id=3, nodes=[node(0x7A1, 1, 24, rnd="pad")])]

    def show_layout(name, layout_name, desc, nodes, seed, **kw):
        return layout_image(name, layout_name, desc, padded([dict(id=1, nodes=nodes)]), seed=seed, **kw)

    def show_table(name, desc, nodes, seed, hidden=()):
        img, lay = show_layout(name, "first_family", desc, nodes, seed)
        lines.append(tables_line(name, lay, hidden))

    show_table("show_tables_basic.sample", "the tables of dir_tables_basic in the variant of three modules",
               t1_nodes, 110)
    show_table("show_tables_values.sample", "the tables of dir_tables_values in the variant of three modules",
               t4_nodes, 111)
    show_table("show_tables_hidden.sample", "node 38 is hidden as a whole, in the variant of three modules",
               t5_nodes, 112, hidden=(38,))
    t = "t6"
    show_table(
        "show_tables_escape.sample",
        "names with a direction mark, a zero-width character, a quote and a control character",
        table_nodes(
            t,
            dict(live=[0, 1], recs={0: channel_rec(t, 38, 0, 120, "Dir\u202eMark\u200bZW\"Q"),
                                    1: put(channel_rec(t, 38, 1, 120, "Ctl"), 6, b"\x1b\x00")}),
            dict(live=[0], recs={0: channel_rec(t, 39, 0, 100, "Analog A")}),
            dict(live=[0], recs={0: contact_rec(t, 0, "Contact A")}),
            dict(live=[0], recs={0: zone_rec(t, 0, "Zone A", 1, 1, 0, 0)}),
            [list_rec(t, 0, 1, 1, 10, 20, member_entries([(1, 0)]))]),
        113)
    # the fields of the request's tables: every field at each of its test values
    t = "f1"
    digits = [(i * 7 + 3) % 10 for i in range(16)]
    phones = {0: (0, []), 1: (1, [7]), 2: (16, list(range(1, 10)) + [0, 9, 8, 7, 6, 5, 4]), 3: (17, digits),
              4: (3, [1, 10, 3]), 5: (2, [4, 2]), 6: (0, [])}

    def phone_bytes(n, d):
        return bytes([n]) + bytes(d) + bytes(digits[len(d):])

    c_special = {i: {"phone_number": phone_bytes(*phones[i])} for i in range(5)}
    d_names = ["Digital %d" % i for i in range(9)]
    n38 = field_records(t, 38, 120, 9, d_names)
    n38[9] = b"\xff" * 120
    n39 = field_records(t, 39, 100, 8, ["Analog %d" % i for i in range(8)])
    n39[8] = b"\xff" * 100
    n704 = field_records(t, 704, 160, 5, ["Contact %d" % i for i in range(5)], c_special)
    n704[5] = field_record(t, 704, 5, 160, "Stale Contact", dict(
        {f[0]: 1 for f in F704 if f[4] != "phone"}, phone_number=phone_bytes(*phones[5])))
    n704[6] = b"\x00" * 160
    n704[7] = b"\xff" * 160
    table_image(
        "dir_fields_basic.sample",
        "every field of the channels and the contacts at each of its test values; a live, a stale, an empty and an all-ones contact",
        table_nodes(t, dict(live=list(range(10)), recs=n38), dict(live=list(range(9)), recs=n39),
                    dict(live=[0, 1, 2, 3, 4], recs=n704),
                    dict(live=[0], recs={0: zone_rec(t, 0, "Zone F", 1, 1, 0, 0)}),
                    [list_rec(t, 0, 1, 1, 10, 20, member_entries([(1, 0)]))]),
        seed=130)
    t = "f2"
    n38 = field_records(t, 38, 120, 2, ["Unlisted A", "Unlisted B"])
    n38[0] = field_record(t, 38, 0, 120, "Unlisted A", dict(
        {f[0]: test_values(f)[0] for f in F38 if f[4] != "phone"}, transmit_contact=1))
    table_image(
        "dir_fields_unlisted.sample",
        "a transmit contact names a slot of a contacts node that has no live count",
        table_nodes(t, dict(live=[0, 1], recs=n38), dict(live=[0], recs={0: channel_rec(t, 39, 0, 100, "Analog A")}),
                    dict(live=None, recs={0: contact_rec(t, 0, "Unlisted One"), 1: contact_rec(t, 1, "Unlisted Two")}),
                    dict(live=[0], recs={0: zone_rec(t, 0, "Zone F", 1, 1, 0, 0)}),
                    [list_rec(t, 0, 1, 1, 10, 20, member_entries([(1, 0)]))]),
        seed=131)
    show_table("show_fields_basic.sample", "the fields of dir_fields_basic in the variant of three modules",
               table_nodes("f3", dict(live=list(range(10)), recs={
                   **field_records("f3", 38, 120, 9, d_names), 9: b"\xff" * 120}),
                   dict(live=[0, 1], recs=field_records("f3", 39, 100, 2, ["Analog 0", "Analog 1"])),
                   dict(live=[0, 1, 2, 3, 4], recs=field_records("f3", 704, 160, 5, ["Contact %d" % i for i in range(5)],
                                                                 c_special)),
                   dict(live=[0], recs={0: zone_rec("f3", 0, "Zone F", 1, 1, 0, 0)}),
                   [list_rec("f3", 0, 1, 1, 10, 20, member_entries([(1, 0)]))]),
               132)
    show_layout("show_older.sample", "older_family", "the older family in the variant of three modules",
                deciding("older_family", "sh1"), 114)
    show_layout("show_unknown.sample", "not_known", "a deciding node is absent, in the variant of three modules",
                [n for n in deciding("first_family", "sh2") if n["id"] != 36], 115)
    show_layout("show_secret_all.sample", "first_family",
                "every kind of hidden region present, in the variant of three modules",
                deciding("first_family", "sh3") + listed_nodes("sh3", every), 116)

    # a finding of the directory, in the variant of three modules
    fmods = fault_modules() + [dict(id=3, nodes=[node(0x40, 2, 6)])]
    img, lay = build_image(fmods, seed=117)
    nl = lay["modules"][0]["nodes"][1]
    put32(img, nl["start"] + 4, 5)
    img[nl["start"] + 6:nl["start"] + 10] = u32(0x20)
    add_image("dir_fault_show_finding.sample", img, "k is greater than N, in the variant of three modules", lay,
              findings=[("live_count_exceeds_records", "1", "33")], nodes_skip=((0, 1),))

    # a known pattern in the unknown bytes of a table record and of another node, and a name at the place of the
    # display name of the image
    img, lay = build_image(padded([dict(id=1, nodes=[node(700, 2, 400, rnd="p1")] + deciding("first_family", "p2") +
                                        listed_nodes("p2", [1, 135, 508]))]), seed=118, rnd_header=True)
    n700, n38 = lay["modules"][0]["nodes"][0], lay["modules"][0]["nodes"][1]
    assert n700["nd"]["id"] == 700 and n38["nd"]["id"] == 38
    assert n700["data"] + 400 <= 0x322 and 0x322 + 32 <= n700["data"] + 800
    places = [0x20, 0x80, n700["data"] + 8, n38["data"] + 96]
    for at in places:
        img[at:at + len(PLANT)] = PLANT
    img[0x322:0x322 + 32] = name_bytes("Planted Owner")
    add_image("show_planted.sample", img, "a known pattern in unknown bytes and a name at the display name place", lay)
    lines.append(layout_line("show_planted.sample", "first_family"))
    lines.extend(range_lines("show_planted.sample", expected_ranges("first_family", lay, len(img))))
    lines.append({"file": "show_planted.sample", "type": "planted", "pattern": PLANT.hex(),
                  "positions": ",".join(str(p) for p in places)})

    return files, lines


def manifest_text(lines):
    out = [json.dumps(e, separators=(", ", ": "), sort_keys=False) for e in lines]
    return "[\n" + ",\n".join(out) + "\n]\n"


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    os.makedirs(out, exist_ok=True)
    files, lines = build()
    for name, data in files.items():
        with open(os.path.join(out, name), "wb") as f:
            f.write(data)
    with open(os.path.join(out, "MANIFEST.json"), "w", newline="\n") as f:
        f.write(manifest_text(lines))


if __name__ == "__main__":
    main()
