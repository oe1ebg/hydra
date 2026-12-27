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


def node(nid, n, reclen, live=None, sub=False, hdr_id=None, fill=None, junk=False, raw06=0x20, raw0a=0x00A5A5A5,
         bits0=0, bits4=0, table=True):
    """One node. live=None gives k = 0 (no record is live); else the live physical indices in logical order.
    The entry table has one slot per record, the live ones first; table=False leaves it out of the image. fill maps a physical index to 'zero', 'ff' or 'stale'. bits0 and bits4 are extra bits, without a
    name, of the u32 at +0x00 and of the u32 at +0x04."""
    return dict(id=nid, n=n, reclen=reclen, live=live, sub=sub, hdr_id=nid if hdr_id is None else hdr_id,
                fill=fill or {}, junk=junk, raw06=raw06, raw0a=raw0a, bits0=bits0, bits4=bits4, table=table)


def build_node(nd):
    n, rl, live = nd["n"], nd["reclen"], nd["live"] or []
    k = len(live)
    records = []
    for i in range(n):
        kind = nd["fill"].get(i)
        if kind == "zero":
            rec = b"\x00" * rl
        elif kind == "ff":
            rec = b"\xff" * rl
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


def build_image(mods, seed=1, wide=True, bit0=0, model=b"SYN-DIR-A1", string=b"Synthetic Directory Radio"):
    """Return (image, layout). mods is a list of dicts: id, nodes, optional addr_order, optional
    alias (more node table entries, with new ids, that all point at node 0) and optional bits (extra bits of the
    module header dword 0)."""
    img = bytearray(((i * 131 + seed * 17 + (i >> 8) * 29) & 0xFF) for i in range(HEADER))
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
