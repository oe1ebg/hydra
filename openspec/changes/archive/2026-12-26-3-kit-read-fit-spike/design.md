## Context

Question: does the codeplug read of the first family fit the pinned kit, and what must the pack write itself?

Kit commit examined: the one in `[workspace.dependencies]` of the workspace manifest, rigpack rev `6b4ac42…`
(short rev `6b4ac42`). Kit files are cited as `rigpack@6b4ac42:<path>:<lines>`. Paths without a crate prefix
are kit paths. Line numbers are those of that commit.

Source kind of every protocol fact below: analysis of the vendor protocol. A value that only one verified model
confirmed is marked *unconfirmed*.

### Protocol facts used

- Link: vendor bulk endpoints. One OUT transfer per request, one IN transfer per answer.
- Outer layer: start byte, opcode, packet number, length, and a 16-bit ones'-complement checksum. The checksum
  covers the whole packet. Its field (little-endian, offset 10) is zero during the computation. The bytes are
  summed as little-endian words, the carries are folded, and the result is inverted.
- Inner layer: start byte `0x02`, u16 LE opcode at 1, u16 LE payload length at 3, payload at 5, a 1-byte
  checksum, end byte `0x03`. The inner frame is `7 + length` bytes. The inner checksum is
  `(inverted 8-bit sum of opcode, length and payload bytes + 0x33) & 0xFF`. An answer opcode is the request
  opcode OR `0x8000`.
- Session: connect; identity queries (answered outside the read mode; model and firmware come only from them);
  enter the read mode; a prepare step with a wait of about 2 to 3 s; block reads of 1500 bytes; leave the read
  mode. The leave frame is also sent after any failure. A failed block is retried up to 3 times, 50 ms apart.
- Prepare answer body: compressed stream length (u32 LE at offset 2) and image size (u32 LE at offset 6).
- There is no last-block flag. The read ends when address + length equals the stream length.
- The stream is about 90 to 105 KB (about 60 to 70 blocks). The image is about 4.5 MB. *Unconfirmed*: these
  sizes, the prepare wait, the retry count and the retry delay. One verified model confirmed them.
- *Unconfirmed*: the size field in the stream header of the first block.

## Question 1: which read shape fits?

- **Plan shape: does not fit.** The `block_plan` has a fixed image size and fixed ranges
  (`rigpack@6b4ac42:docs/PACKS.md:445-449, 468`). The stream length differs for each read.
- **Grown shape: does not fit.** It takes the total from a size field in the first data block at address 0
  (`rigpack@6b4ac42:docs/PACKS.md:573-576`) and has no prepare step. This read needs the prepare step before
  the first block.
- **Prepared shape: fits the prepare step and the block reads.** It is `prepared_read`
  (`docs/PACKS.md:632-638`) with `crates/rigpack-proto/src/prepared_read.rs`: `PreparedDecl` 29-49
  (`wait_ms`, `size_offset` 2, `size_width` 4, `le`, `min_size`/`max_size`, `block_size` 1500),
  `PreparedHooks` 102-116, `begin` 169-174 (the prepare frame is its first frame), `answer` 176-245
  (blocks only after the answer, the last block shorter, `Done(Image)` of the stream bytes).

The pack writes these parts itself:

| Part | Class |
| --- | --- |
| (a) `PreparedHooks`: build the two-layer frames and check both checksums of the answers (`AnswerError::Checksum`). | Ordinary pack code. The hooks exist for this. |
| (b) `DriverPack::prepared_machine`. Its default is a pack error (`docs/PACKS.md:637-638`). | Ordinary pack code. |
| (c) A pack machine around `PreparedRead`. It sends the enter frame before the prepare frame and the leave frame after the last block. It reports `Machine::mode` and `Machine::leave_frame`, so the session core sends the leave frame once after a failure, an interrupt or a disconnect (`crates/rigpack-proto/src/machine.rs:48-56, 101-124`). `PreparedRead` has none of these. | Workaround of a missing kit layer. Kit issue 4. |
| (d) The block retry. `PreparedRead` does not override `Flow::retry_failure` (`machine.rs:188-192`). The driver retries only a sequence that declares `retry.block_read` (`crates/rigpack-io/src/driver/mod.rs:160-163`). | Workaround. Kit issue 4. |
| (e) The identity queries as `DriverPack::identify_machine`, on the gate of the empty session (`docs/PACKS.md:1013-1017`). | Ordinary pack code. |
| (f) The decompression of the stream, if the saved image is the decompressed image. | Ordinary pack code, not a kit layer. |

## Question 2: does the driver accept a model and a size that are not declared before the read?

No.

- `Driver::read` and `read_with` take an expected `Identity` (model, firmware, size) before anything is
  opened (`crates/rigpack-io/src/driver/mod.rs:146-157`; `flow.rs:1100-1111`).
- For `ReadMode::Prepared`, the expected identity is the caller's, unchanged
  (`crates/rigpack-io/src/driver/rules.rs:804-825`). After the read, the model must be equal
  (`model-mismatch`, `rules.rs:829-838`). The length read and the identity's size must both equal the
  expected size (`size-mismatch`, `rules.rs:841-853`; `flow.rs:1126-1133`). Only a grown read takes the size
  from the read (`rules.rs:814-820`).
- The model can come before the read from the identify machine, because the identity queries are answered
  outside the read mode.
- A prepared machine that returns the raw stream always meets `size-mismatch`: the stream length changes with
  the radio content.
- A machine that returns the decompressed image passes only when the pack holds a fixed image size for each
  verified model. For a model that is not verified, the size is not known before the read.

Kit issue 1 covers this gap.

## Question 3: can the gate bound the block reads when the stream length is unknown?

Yes to a fixed limit. No to the announced stream length.

- The session bounds are fixed for a run. They come only from `DriverPack::session(&Identity)` before the
  run, and they only narrow (`docs/PACKS.md:992-993, 1021-1023`;
  `crates/rigpack-proto/src/gate/mod.rs:140` and following).
- A structured block-read entry can use the `address_range` predicate with a named `bound`. The predicate
  refuses a frame whose address + length passes the bound
  (`crates/rigpack-proto/src/gate/matcher.rs:119-137`). The nested `payload` predicate applies recursively
  through the outer and the inner layer (`matcher.rs:143-148`). With the bound set to the `max_size` of
  `prepared_read`, every block read stays below that fixed limit.
- Nothing narrows a bound on the read path. `DriverPack::announced` is called only for write-path frames that
  the gate admitted, and it reads the value from a frame that is sent, not from an answer
  (`docs/PACKS.md:996-1001`).

Read allowlist for this read: the identity queries (without a session bound), enter, prepare, block read
(bounded as above) and leave. The leave frame that the session core sends after a failure also passes the
gate (`machine.rs:115-124`).

Kit issue 2 covers the announced-length gap.

## Question 4: can gate matchers work on frames with the two checksums?

Yes with a pack refinement. No as a kit checksum kind.

- A `binary` frame layout accepts only the checksum kind `sum8`: the byte at `at` is the sum from `start` to
  `end`, modulo 256 (`rigpack@6b4ac42:spec/schema/protocol.schema.json:2630-2656`; `docs/PACKS.md:922-926`).
  Neither the outer 16-bit ones'-complement checksum nor the inner checksum (inverted sum + constant) is a
  kit kind.
- A layout without a `checksum` still parses its fields. A pack `Refinement`
  (`accepts: fn(&FrameView) -> bool`, with the whole frame through `FrameView::bytes`) can recompute both
  checksums. A refinement only narrows (`crates/rigpack-proto/src/gate/mod.rs:118-124`;
  `gate/layout.rs:20-41`).
- Consequence: the kit does not check these checksums itself, and the reference twin of the differential
  corpus implements no refinement (`docs/PACKS.md:967-974`).

Kit issue 3 covers this gap.

## Kit issue texts

The issues are not filed by this change. Filing is the owner's step. The texts use generic words.

### Issue 1: A prepared read whose expected size comes from a declared size source

- **Problem.** For a prepared read, the driver compares the size of the result with the size in the expected
  identity that the caller gives before the run. A pack for a radio family that announces the size only in
  the prepare answer cannot know the size of a model that is not verified.
- **Proposed change.** Add a read mode, or an extension of the prepared read, in which the expected size
  comes from the run's own declared size source (for example the prepare answer) within the declared
  `min_size` and `max_size`. The model is still compared.
- **Acceptance.** A test with a synthetic pack shows: a size inside the limits passes; a size outside the
  limits fails; a different model fails with `model-mismatch`; the existing prepared mode is unchanged.

### Issue 2: A read-path bound that an admitted answer narrows

- **Problem.** The session bounds are fixed before the run. A block-read bound can use only a fixed limit,
  not the length that the prepare answer announces.
- **Proposed change.** Let the pack name a bound that an admitted answer narrows to a size it announces.
  The bound never rises.
- **Acceptance.** A test with a synthetic pack shows: after the answer, a block read past the announced size
  is refused; an answer that announces more than the current bound does not raise it; the write-path
  `announced` rule is unchanged.

### Issue 3: Frame-layout checksum kinds

- **Problem.** A `binary` frame layout knows only `sum8`. Some protocols use a 16-bit ones'-complement sum,
  and some use an inverted 8-bit sum plus a constant. The kit cannot check them, and each pack must write a
  refinement.
- **Proposed change.** Add two checksum kinds. (1) A 16-bit ones'-complement sum over little-endian words of
  a declared span, with the checksum field set to zero during the computation, the carries folded and the
  result inverted. (2) An inverted 8-bit sum plus a declared constant over a declared span.
- **Acceptance.** Schema tests and differential corpus cases for both kinds, with valid and invalid frames;
  the reference twin implements both.

### Issue 4: Declared enter and leave steps and block retry for the prepared read

- **Problem.** `PreparedRead` has no enter step, no leave step and no block retry. A pack must write a
  machine around it, and report the mode and the leave frame itself.
- **Proposed change.** Let the `prepared_read` declaration name an enter frame, a leave frame and a block
  retry. The machine reports `Machine::mode` and `Machine::leave_frame` from them, and overrides
  `Flow::retry_failure`.
- **Acceptance.** A test with a synthetic pack shows: the enter frame comes before the prepare frame; the
  leave frame is sent once after the last block and once after a failure, an interrupt or a disconnect; a
  failed block is retried up to the declared count and delay.

## Decision

No compile-only sketch was needed. Each answer rests on cited kit files, so a sketch would add no proof.
The manifests, the lock file and the kit pin do not change.

## Consequences

- The next changes can write the pack parts (a), (b), (e) and (f) with the current kit.
- Parts (c) and (d) need a pack workaround until kit issue 4 is done. The owner decides whether to wait.
- Without kit issues 1 and 2, the read works only for a model with a known image size, and the gate bound is
  a fixed limit.
- Without kit issue 3, the pack checks both checksums in a refinement.
- This change adds no requirement, so the rules do not archive it. Archive it by hand when the follow-up
  changes start.
