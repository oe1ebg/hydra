## Why

The review of the codeplug read (change `codeplug-read`) left open points: facts that the text calls synthetic, three rules
of H4.6 and H4.7 that went missing, Tests lines that name tests that do not exist, two wrong code comments, a hash in the
output, files that the command does not protect enough, and tests that were missing. This change closes them before the
merge.

## What Changes

- The Purpose of `codeplug-read` and the design of this change give each stream fact one source kind and mark the
  unconfirmed facts. The design of this change says that it corrects the archived design on these points.
- `read-gate` H4.6 and H4.7 get back three rules: the gate of the identify step has no target, a leave failure is attached
  to the first error, and a late answer before the leave answer fails the read. The Tests line of H4.7 names real tests.
- `codeplug-read` and `radio-identity`: each Tests line names only tests that exist (H6.1, H5.4 and the lines that this
  change edits).
- `codeplug-read` H6.18 names one exception: with `--keep-packed`, the kit's file name of the kept stream holds a hash.
- `radio-read` checks the parent folder of OUT before the first open (H6.15), names a partial OUT that cannot be removed
  (H6.15), and gives mode 0600 to the kept files after the driver returns, with a warning for a backup folder that other
  users can read (H6.14).
- The hook object compares the size at offset 5 of the stream with the image size of the prepare answer (owner addition A).
  This was already done by the change `codeplug-read`, and the test
  `an_image_size_that_differs_from_the_prepare_answer_ends_the_read_at_the_first_block` shows it: a read whose size at
  offset 5 differs ends at the first block with one leave frame and no file. The description of the earlier pull request
  is out of date on this point.
- Two code comments become correct (the answer error comment in `proto/answer.rs`, the private folder comment in
  `product/src/read.rs`). No behaviour changes.
- New tests: the size bound hook, the create-new open of OUT, the mode 0700 of the private folder, a stream length field
  that differs, the kept stream path in each error after the driver, planted values in all outputs, a partial write, and a
  stream with a match distance over the dictionary (new file in `conformance/stream`).

## Out of scope

- A change of the kit. A leave frame after a panic and the discard window that ends at an empty packet are limits of the
  kit (see the design). They need a rigpack issue, not a task here.
- A change of the decoder code in `packs/hytera/src/unpack/mod.rs`.
- A change of a frame, the step order, a read allowance or the result of a good read.
- Any session with a real radio.

## Kit layers used

The kit's gate, the prepared-announced read, the backup folder probe (`probe_backup_dir`), and the fake USB. No kit
change.
