## Context

The kit runs a prepared-announced read: connect (schema 1.3.0), enter, prepare, blocks, leave. The pack supplies the
hooks, the declaration and the identity of the packed stream. The owner approved the decisions below.

## Decisions

1. **Own decoder.** A small LZMA1 decoder in the pack, in pure Rust, with the workspace's ban on unsafe code and no
   new crate. It knows every byte it uses, so it can refuse extra bytes and accept an optional end marker. Limits:
   1 MiB dictionary, 64 MiB output. Rejected: `lzma-rs` and `lzma-rust2` (a new dependency, a licence review and an
   unchecked end-of-stream behaviour).
2. **Product id in the pack.** The kit gate does not know the product id of the open device. The read gets a
   declaration narrowed to the row 0x0A11 (`UsbSettings::for_product`), so the kit's opener refuses any other device
   before a frame. Rejected: a check in the gate (the kit has none) and a check after the open (a frame could go out).
3. **Two opens.** The identify run opens the device with the full declaration, the read with the narrowed one. Between
   them the pack decides from the family and the model status. No option sets the family.
4. **Hooks.** The enter hook never returns Nak, so every bad enter answer gets the kit's leave frame. The hook object of
   one read keeps the image size of the prepare answer and compares it at the block of address 0 with the size at
   offset 5 of the stream (answer error Unexpected). This state is private to the object, in `src/read`.
5. **Identity of the stream.** The model comes from the model string of the image header (0x3C, 28 bytes), not from the
   model code. The kit compares it exactly with the identify result.
6. **Checks after the driver.** The header and directory check (H8.1), the module table length and the stream length
   field at offset 9 run after the driver returns, each with its own reason. With `--keep-packed` the stream stays.
7. **Files.** The driver saves the stream in a private temporary folder (removed at every end) or, with
   `--keep-packed`, in the product's backup folder. OUT is created with `create_new` and mode 0600; a failed write
   removes the partial file that this run made.
8. **Interrupt.** `radio-read` declares `opens_radio` and passes the handle to the interruptible entries.
9. **Synthetic streams.** Streams with an end marker are fixed input from the standard library; streams without one come
   from the generator's own encoder, which codes a list of operations so that every symbol type is used. Each is decoded
   again with the standard library.

## Kit gaps

- The identity hook returns only "no identity", so the kit's error loses the reason (not unpacked, or no model text).
  The command says so in its hint. Report to rigpack: a hook that can give a reason.
- A late answer before the leave answer, extra bytes behind an answer and the missing text of a hook error are
  accepted: the pack's checks and the kit's leave record cover them.

## Unconfirmed

The stream header fields (properties 0x5D, the size at offset 5, the length at offset 9, a first body byte of 0), the
model string offset, the module table rule, the position of the image size in the prepare answer and the discard
window of 50 ms come from synthetic data and are unconfirmed until bench session 2.

## Frames

The read allowlist is unchanged: ten entries for 0x0A11, six for 0x0A12, an empty write set. The gate refuses every
other frame.
