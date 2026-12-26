## Why

The first read of a real radio needs a safe start. Before any frame, the pack must say which USB devices it
accepts and which interface and endpoints it uses. Safety rule S5 says that a device with an unlisted product id,
or in its firmware-loader mode, gets no frame.

## What Changes

- The pack declares the vendor id and the table of known product ids in the `usb` object of its protocol
  declaration. Each row has the interface and the bulk endpoints.
- The kit's opener applies this table when a session starts. It refuses every other device with a stated reason,
  before any claim and before any frame.
- New capability `usb-discovery` (capability 2).

## Out of scope

- A listing command. It comes with `product-cli`, after a rigpack issue adds a read-only listing API.
- A product crate and any command.
- A separate reason for the firmware-loader mode. Until the kit can declare refused ids, a loader device is
  refused as not of the vendor.
- Windows. Linux and macOS are the supported hosts.
- Any frame, any read allowlist entry, any change of the gate.

## Kit layers used

- `rigpack-proto`: the `usb` object of the protocol and its loader (`UsbSettings`, the `layouts` table).
- `rigpack-io`: the USB opener and its descriptor check. Its fake USB serves the tests only.
- Gaps, as rigpack issues for the owner to open, in generic words: a read-only USB listing API, and declared
  refused ids with a reason.

## Impact

- New dependencies `rigpack-io` (feature `usb`, which pulls in `nusb`) and `rigpack-proto`, at the pinned kit
  commit. The pin does not move.
- Safety paths touched: the protocol declaration of the pack. Rule S1 applies (REQ H2.7).
