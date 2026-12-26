## Context

The pack needs to say which USB devices it accepts, and the session must refuse the rest before any frame.
The kit holds a `usb` declaration with a table of product ids (`layouts`), and its opener checks the descriptor
of a found device against the row before any configuration, claim or transfer.

## Decisions

1. **Declare, do not copy.** The table is data in the pack's protocol declaration. The pack holds no copy of the
   settings type, the device search or the opener. It builds the kit's opener from the declaration.
2. **Refusals come from the kit's opener.** An unlisted product id gives the layout-mismatch error ("has no row").
   A wrong descriptor gives the same error with the mismatch named. A device of another vendor is not found.
3. **Firmware-loader mode is refused as not of the vendor.** The kit cannot declare refused ids yet. A separate
   reason waits for a rigpack issue.
4. **Product id 0x0A21 stays unlisted.** It is refused as not listed.
5. **0x0A11 declares endpoints 0x01 and 0x81 only.** The interrupt IN endpoint 0x82 is not declared.
6. **Composite device.** The kit claims only the declared interface (5 for 0x0A12). Interface 2 is never claimed.
7. **Placeholder protocol entries.** The protocol schema requires one framing, one step and one sequence. The
   pack holds one placeholder of each, marked as a guess. The read allowlist is absent: no frame passes the gate.

## Rejected alternatives

- A listing command in this change: the kit has no read-only listing API.
- A pack-owned device search: it would copy a kit layer.

## Consequences

- No frame can be sent by this change. Later changes add frames behind the gate.
- The placeholders go away when the frame protocol arrives.
