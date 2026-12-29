# codeplug-read Specification

## Purpose

The read of the codeplug of a first-family radio over USB, with the command `radio-read`. The pack identifies the radio,
decides from the family, the model status and the product id whether the read may start, and runs the kit's
prepared-announced read. The kit's driver saves the packed stream. The pack unpacks it in memory with its own LZMA1
decoder, checks the image and gives the bare image. The read has no write path: the write set stays empty (safety rules
S1, S2 and S5). Facts about the packed stream (the header fields, the first body byte, the model string offset, the
module table rule, the discard window) come from synthetic data and are unconfirmed until a real radio shows them.

## Requirements

### Requirement: H6.1 Start rule
The read SHALL start only after an identify run that gives a model text of the first family. The family SHALL come from the declared patterns only; no option and no environment variable changes it. The model access SHALL report read as allowed exactly for first-family model texts and write as not allowed for every model.

Tests: `the_status_and_the_family_decide_before_the_read`, `only_a_first_family_text_has_the_read_allowance_and_no_model_the_write_allowance`

#### Scenario: Family not first
- **WHEN** the identify run gives a model text that is not of the first family, also with the flag
- **THEN** the run ends with an error that names the family, the fake USB records no enter frame and no second open

### Requirement: H6.2 Untested model
A model with the status unverified or unknown SHALL be read only with the flag `--allow-untested-model`. The pack's public read function SHALL enforce this. The flag SHALL NOT be stored and SHALL have no effect on a family that is not known.

Tests: `the_status_and_the_family_decide_before_the_read`

#### Scenario: Without the flag
- **WHEN** the model is unverified or unknown and the flag is not given
- **THEN** the run ends after the identify with an error that names the model, its status and the flag, and a second run without the flag is refused again

#### Scenario: With the flag
- **WHEN** the flag is given
- **THEN** the read completes

### Requirement: H6.3 Product id
Only a device with product id 0x0A11 SHALL be opened for the read. The pack SHALL give the opener of the read a declaration narrowed to that product id, so any other product id is refused before a frame goes out. The read session SHALL have the target 0a11.

Tests: `a_device_of_another_product_id_is_not_opened_for_the_read`

#### Scenario: Other product id
- **WHEN** the device has product id 0x0A12 and a first-family model
- **THEN** the identify run works, the read is refused at its open, and the fake USB records no frame of the read open

### Requirement: H6.4 Frames of the read
A good read SHALL open the device twice and send only allowlisted frames, each once through the kit gate, except a block read, which the kit repeats at most two times. The pack SHALL have no loop, retry or leave code of its own for the read.

Tests: `a_good_read_sends_the_frames_in_order_and_gives_the_image`

#### Scenario: Frame list
- **WHEN** a full read runs against the fake radio
- **THEN** the fake USB records two opens and these frames in order: first open, connect and the five identity queries; second open, the discard window with receives only, connect, enter, prepare, the block reads, one leave frame

### Requirement: H6.5 Block bound
Block addresses SHALL start at 0 and run without a gap, and the last block SHALL end at the stream length. The read session SHALL hold the bound `stream_length` at the declared maximum, and the hook `size_bound` SHALL name it, so that the kit narrows it to the announced length.

Tests: `the_block_addresses_start_at_0_and_have_no_gap`, `the_gate_admits_blocks_only_up_to_the_announced_length`

#### Scenario: Block addresses
- **WHEN** the stream length is a multiple of 1500, and when it is not
- **THEN** the block addresses start at 0, have no gap and end at the stream length

### Requirement: H6.6 Connect step
The declaration SHALL use the kit's schema 1.3.0 and declare `connect_step` and `discard_ms` 50 (design value, unconfirmed). The pack hooks SHALL supply the connect frame and the check of its answer. A failed connect step SHALL end the run with no enter, prepare or leave frame, and the run SHALL NOT repeat by itself.

Tests: `the_declaration_has_the_connect_step_and_the_discard_window`, `a_lost_connect_answer_at_the_second_open_ends_at_the_connect_step`

#### Scenario: No connect answer
- **WHEN** the second open gets no connect answer
- **THEN** the run ends with a timeout at the connect step and no enter or leave frame is sent

#### Scenario: No reset
- **WHEN** the declaration is read
- **THEN** the kit switch `usb.reset_on_start` is off

### Requirement: H6.7 Leave
After the enter frame is sent, the leave frame SHALL be sent exactly once after the last block, and once after a failure, a timeout, a refusal or an interrupt. The enter hook SHALL never return Nak, also for a status that is not zero. No file SHALL be saved after a failure.

Tests: `a_failure_at_each_step_sends_one_leave_frame_after_the_enter_frame`

#### Scenario: Failure at a step
- **WHEN** the enter answer is lost, damaged, of the wrong opcode or of a non-zero status, or the fake radio fails at the prepare or a block step
- **THEN** the fake radio counts exactly one leave frame, no prepare frame follows a bad enter answer, and no file is saved

### Requirement: H6.8 Hints
For an error at the enter step the command SHALL add that the radio may be protected by a password. When the leave answer is missing, it SHALL add the hint to switch the radio off and on. When the second open gets no connect answer, it SHALL tell the user to disconnect the USB cable, connect it again and repeat the command.

Tests: `a_failure_at_each_step_sends_one_leave_frame_after_the_enter_frame`, `a_lost_connect_answer_at_the_second_open_ends_at_the_connect_step`

#### Scenario: Hints
- **WHEN** the run fails at the enter step, at the leave step, or at the connect step of the second open
- **THEN** the error holds the password hint, the off-and-on hint, or the cable hint

### Requirement: H6.9 Unpacker
The pack SHALL unpack the packed stream in memory with its own LZMA1 decoder (no new crate, no unsafe code). It SHALL check the properties byte 0x5D, take the dictionary size from the header (at most 1 MiB) and the unpacked size from the 32-bit field at offset 5 (at most 64 MiB), and grow its output only as it decodes.

Tests: `every_synthetic_stream_unpacks_to_its_image`, `the_header_checks_name_their_reason`, `an_image_of_4_5_mb_unpacks`

#### Scenario: Good streams
- **WHEN** a synthetic stream with or without an end marker is unpacked
- **THEN** the result equals the generator's image

#### Scenario: Header
- **WHEN** a stream has other properties, a dictionary of 1 MiB plus one, a wrong size field or a size field over 64 MiB
- **THEN** a stated error comes before any large allocation

### Requirement: H6.10 End of the stream
The first body byte SHALL be 0. After the last output byte only an end marker or nothing SHALL follow; the range coder code value SHALL be 0 and no byte SHALL be left. An error SHALL name the reason and give counts only. For a changed byte the result SHALL be an error or the exact bytes that the standard library's decoder gives.

Tests: `a_cut_or_extended_stream_gives_a_stated_error`, `a_changed_byte_gives_the_result_of_the_standard_library`

#### Scenario: Cut or extended
- **WHEN** a stream is cut at any length or has bytes added
- **THEN** a stated error comes, without a panic, and the error text holds no stream or image byte

### Requirement: H6.11 Size fields
The size at offset 5 SHALL equal the length of the unpacked image. The hook object of one read SHALL keep the image size of the accepted prepare answer and compare it with the size at offset 5 at the block of address 0; a difference SHALL be the answer error Unexpected. A difference between offset 9 and the stream length SHALL be a warning.

Tests: `the_checks_of_the_image`, `an_image_size_that_differs_from_the_prepare_answer_ends_the_read_at_the_first_block`

#### Scenario: Image size differs from the prepare answer
- **WHEN** the size at offset 5 differs from the image size of the prepare answer
- **THEN** no repeat and no further block follow, one leave frame is sent and no file is saved

#### Scenario: Offset 9
- **WHEN** the length at offset 9 differs from the stream length
- **THEN** a warning goes to stderr and the read is good

### Requirement: H6.12 Checks of the image
After the driver returns, the unpacked image SHALL pass the header and directory check of image-directory (H8.1), and its length SHALL equal the module table position at 0xC4 plus 5 bytes for each module. A failure SHALL be an error with its own reason and no OUT; with `--keep-packed` the stream stays.

Tests: `the_checks_of_the_image`

#### Scenario: Image checks
- **WHEN** the image fails the header check, or its length differs from the module table length
- **THEN** the run ends with an error that names the reason and no OUT is written

### Requirement: H6.13 Identity of the stream
The DriverPack identity hook SHALL unpack the stream and take the model from the model string of the image header (0x3C, 28 bytes, up to the first zero byte), not from the model code at 0x0B. Its size SHALL be the packed stream length. A stream that does not unpack, or an image with no model text, SHALL give no identity, and the command SHALL say so.

Tests: `a_model_that_differs_or_a_stream_that_does_not_unpack_gives_no_file`

#### Scenario: Model differs
- **WHEN** the model string of the image differs from the identify answer
- **THEN** the run ends with an error and no OUT

#### Scenario: Whole model string
- **WHEN** the model string has 28 bytes and no zero byte
- **THEN** all 28 bytes are the model

### Requirement: H6.14 Saved stream
The kit driver SHALL save the packed stream and its sidecar in the backup folder that the command gives: by default a new private folder (mode 0700 on Unix) in the system temporary folder, removed at every end of the run that the command controls; with `--keep-packed` the product's normal kit backup folder, and both files stay.

Tests: `a_good_read_writes_the_image_and_leaves_no_packed_stream`, `json_has_exactly_the_members_and_keep_packed_keeps_both_files`

#### Scenario: Private folder
- **WHEN** a run ends without the flag, good or not
- **THEN** no packed stream, sidecar or private folder is left

#### Scenario: Folder cannot be removed
- **WHEN** the private folder cannot be removed
- **THEN** the image stays and a warning on stderr names the folder

### Requirement: H6.15 Output file
The command SHALL check OUT before it opens a device. An existing file at OUT SHALL be refused and SHALL NOT be overwritten at any point. The image SHALL be written with mode 0600 on Unix. A failed write SHALL fail the run, and no partial OUT that this run created SHALL stay.

Tests: `an_existing_out_and_a_usage_error_open_no_device`, `a_failed_write_of_out_fails_and_a_kept_stream_is_named`

#### Scenario: Existing OUT
- **WHEN** OUT exists
- **THEN** the run exits non-zero, the opener records no open call and the file keeps its bytes

#### Scenario: Failed write
- **WHEN** the image cannot be written, with the flag
- **THEN** the run exits non-zero and the error names the place of the packed stream

### Requirement: H6.16 Interrupt
`radio-read` SHALL declare that it opens a radio and pass `io.interrupt` to the interruptible identify and read entries. Ctrl-C SHALL end the run with the error interrupted at the next progress point and save no file. The help SHALL say that Ctrl-C waits for the radio.

Tests: `an_interrupt_ends_the_run_at_the_next_progress_point`, `ctrl_c_ends_the_run_without_a_file`

#### Scenario: Raised handle
- **WHEN** the handle is raised during identify, at the connect step, while the prepare answer is awaited or at a block
- **THEN** the error is interrupted, one leave frame follows only when enter was sent, and no OUT or packed stream stays

### Requirement: H6.17 Output
The output SHALL show the model, the firmware (not known), the family, the model status, the image size, the layout name, the path of OUT and, with `--keep-packed` only, the path of the packed stream. `--json` SHALL give one object with exactly these members. The output SHALL say that the files can hold passwords, keys and the serial number.

Tests: `a_good_read_writes_the_image_and_leaves_no_packed_stream`, `json_has_exactly_the_members_and_keep_packed_keeps_both_files`

#### Scenario: Members
- **WHEN** a good read runs with and without `--json` and with and without the flag
- **THEN** text and JSON show the same members, and the packed path only with the flag

### Requirement: H6.18 No private values
Errors, warnings, progress, logs, debug text and the output SHALL hold no payload byte, no codeplug content, no private identity value, no serial number and no hash of a content.

Tests: `errors_hold_no_image_or_stream_text`, `a_good_read_writes_the_image_and_leaves_no_packed_stream`

#### Scenario: Planted pattern
- **WHEN** a good run and each failure run
- **THEN** a pattern of the image does not appear in any output, error or debug text

### Requirement: H6.19 Synthetic streams
The synthetic packed streams for the tests SHALL come from a generator in `conformance/stream` with its own MANIFEST, independent of the pack code. It SHALL make streams with an end marker through the standard library (kept as fixed input, because another library version can compress to other bytes) and without one through its own small encoder, and decode each stream of its own encoder with the standard library.

Tests: `every_synthetic_stream_unpacks_to_its_image`

#### Scenario: Regeneration
- **WHEN** `tools/ci.sh` runs
- **THEN** the generator makes the stream folder again, and a missing, extra or changed file shows as a difference

### Requirement: H6.20 Symbol coverage
The streams SHALL together use each symbol type: literal after a match, match, short repeat, all four repeat distances, all three length ranges, short, middle and long distances, and an image larger than the dictionary. An image of about 4.5 MB is made in the test run and not committed. The first conformance comparison of the project checks SHALL leave this folder out.

Tests: `every_synthetic_stream_unpacks_to_its_image`, `an_image_of_4_5_mb_unpacks`

#### Scenario: Show
- **WHEN** `show` opens the OUT of a synthetic read
- **THEN** it exits with 0 and shows the decoded content as for a bare image
