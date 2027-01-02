# codeplug-read Specification

## Purpose

The read of the codeplug of a first-family radio over USB, with the command `radio-read`. The pack identifies the radio,
decides from the family, the model status and the product id whether the read may start, and runs the kit's
prepared-announced read. The kit's driver saves the packed stream. The pack unpacks it in memory with its own LZMA1
decoder, checks the image and gives the bare image. The read has no write path: the write set stays empty (safety rules S1, S2 and S5).

Source kinds of the facts about the packed stream ("radio" is recorded traffic of a real radio, "both" is one radio of
each of two models, "analysis" is analysis of the vendor software or the radio with nothing observed):

- Properties byte 0x5D at offset 0: radio, both.
- Dictionary size at offset 1: radio, both; 4096 in every recorded read.
- Size at offset 5 is the length of the unpacked image: radio, both. The image size in the prepare answer: radio, both
  (it equalled the size at offset 5 in every read).
- Length at offset 9 is the length of the whole stream with its header: radio, both; the owner's session showed no
  difference. A difference still gives only a warning.
- First body byte 0: a rule of the LZMA1 format.
- The last block ends exactly at the announced stream length: radio, one radio, unconfirmed.
- Model text at 0x3C equals the identity answer: radio, one radio of each model, unconfirmed.
- Module table rule (position at 0xC4 plus 5 bytes for each module gives the image length): analysis; it fits the image
  lengths of both models.
- Discard window of 50 ms: a design value.

How a radio ends its packed stream: radio, both. The stream has no end marker and no unused byte, and the final code
value is 0.

Results of the owner's sessions on 2026-12-29 (source kind: radio; the limit applies to each item). Session 1: one
radio of the first listed model (HP785), macOS. Session 2: one radio of the second listed model (HM785), Linux x86_64,
Debian 13.

- A second open without a USB reset is good after another session and between identify and read in one command (HP785
  on macOS; in session 2, the second open inside `radio-read` is good, HM785 on Linux).
- The read is good without the two requests that H4.1 leaves out, 0x0A66 and 0x0201 with index 18 (HP785 on macOS).
- Two reads of an unchanged radio give the same image. A full read takes about 4 seconds (HP785 on macOS).
- Session 2 (HM785 on Linux): `radio-info` is good. Two `radio-read` runs are good, about 5.3 seconds each. The image
  has 4475127 bytes, and the two images are identical. Three runs one after another work without a restart of the
  radio. The content agrees with the radio, and the radio works normally after the reads.
- Ctrl-C during the read: the leave frame was answered, no file stayed and the radio worked without a restart (HP785
  on macOS only). Ctrl-C on the second model is not tested.
- No offset 9 warning appeared (HP785 on macOS, HM785 on Linux).
- Access without rights to the USB device on Linux: `radio-info` ends with the permission message (HM785). `radio-read`
  without rights is not tested.

## Requirements

### Requirement: H6.1 Start rule
The read SHALL start only after an identify run that gives a model text of the first family. The family SHALL come from the declared patterns only; no option and no environment variable changes it. The model access SHALL report read as allowed exactly for first-family model texts and write as not allowed for every model.

Tests: `the_status_and_the_family_decide_before_the_read`, `only_first_family_texts_have_the_read_allowance`, `the_status_gives_no_allowance`

#### Scenario: Family not first
- **WHEN** the identify run gives a model text that is not of the first family, also with the flag
- **THEN** the run ends with an error that names the family, the fake USB records no enter frame and no second open

### Requirement: H6.2 Untested model
A model with the status unverified or unknown SHALL be read only with the flag `--allow-untested-model`. The pack's public read function SHALL enforce this. A model with the status verified SHALL be read without the flag. The flag SHALL NOT be stored and SHALL have no effect on a family that is not known.

Tests: `the_status_and_the_family_decide_before_the_read`, `the_verified_models_are_read_without_the_flag_and_a_changed_text_is_not`

#### Scenario: Verified model
- **WHEN** the model is a verified model of the pack's declaration and the flag is not given
- **THEN** the read completes, gives the image, and the identity has the status verified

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

#### Scenario: Size bound hook
- **WHEN** the prepare answer announces a stream length and the gate of the read session is asked for a block read that ends one byte after it
- **THEN** the hook `size_bound` names the session bound, so the kit narrows the bound to the announced length, and the gate refuses that block read

Tests of this scenario: `the_size_bound_hook_names_the_session_bound_that_the_kit_narrows_to_the_announced_length`

### Requirement: H6.6 Connect step
The declaration SHALL use the kit's schema 1.3.0 and declare `connect_step` and `discard_ms` 50 (design value, unconfirmed). The pack hooks SHALL supply the connect frame and the check of its answer. A failed connect step SHALL end the run with no enter, prepare or leave frame, and the run SHALL NOT repeat by itself.

Tests: `the_declaration_has_the_connect_step_and_the_discard_window`, `a_lost_connect_answer_at_the_second_open_ends_at_the_connect_step`

#### Scenario: No connect answer
- **WHEN** the second open gets no connect answer
- **THEN** the run ends with a timeout at the connect step and no enter or leave frame is sent

#### Scenario: No reset
- **WHEN** the declaration is read
- **THEN** the kit switch `usb.reset_on_start` is off

#### Scenario: Old bytes at the open
- **WHEN** old bytes from the first open wait at the second open, with or without a connect answer
- **THEN** the discard window drops them, a read with a connect answer is good, and a lost connect answer ends the run at the connect step with no enter frame

Tests of this scenario: `old_bytes_at_open_are_dropped_and_the_read_is_good`, `old_bytes_do_not_answer_a_lost_connect_and_the_run_ends_at_connect`

#### Scenario: Old bytes behind an empty packet
- **WHEN** old bytes from the first open follow an empty packet at the second open, and the radio gives no connect answer
- **THEN** the discard window of the kit has ended at the empty packet, so the first old answer is taken as the connect answer; this is a known limit of the kit (see the design of the change `codeplug-read-repair`)
- **AND** the run still gives no image: it fails at the enter step, and the kit sends one leave frame because the enter frame was sent

Tests of this scenario: `old_bytes_behind_an_empty_packet_at_the_open_still_fail_the_run_and_no_image_is_given`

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

#### Scenario: Distance over the dictionary
- **WHEN** a stream has a match distance over the dictionary size of its header, a stream that the standard library refuses
- **THEN** the unpack gives the distance error, without a panic

Tests of this scenario: `a_match_distance_over_the_dictionary_gives_the_distance_error`

### Requirement: H6.11 Size fields
The size at offset 5 SHALL equal the length of the unpacked image. The hook object of one read SHALL keep the image size of the accepted prepare answer and compare it with the size at offset 5 at the block of address 0; a difference SHALL be the answer error Unexpected. A difference between offset 9 and the stream length SHALL be a warning.

Tests: `the_checks_of_the_image`, `an_image_size_that_differs_from_the_prepare_answer_ends_the_read_at_the_first_block`

#### Scenario: Image size differs from the prepare answer
- **WHEN** the size at offset 5 differs from the image size of the prepare answer
- **THEN** no repeat and no further block follow, one leave frame is sent and no file is saved

#### Scenario: Offset 9
- **WHEN** the length at offset 9 differs from the stream length
- **THEN** a warning goes to stderr and the read is good

Tests of this scenario: `a_stream_length_field_that_differs_gives_a_warning_on_stderr_and_a_good_read`

### Requirement: H6.12 Checks of the image
After the driver returns, the unpacked image SHALL pass the header and directory check of image-directory (H8.1), and its length SHALL equal the module table position at 0xC4 plus 5 bytes for each module. A failure SHALL be an error with its own reason and no OUT; with `--keep-packed` the stream stays.

Tests: `the_checks_of_the_image`

#### Scenario: Image checks
- **WHEN** the image fails the header check, or its length differs from the module table length
- **THEN** the run ends with an error that names the reason and no OUT is written

#### Scenario: Kept stream in the error
- **WHEN** the image fails its checks, with and without `--keep-packed`
- **THEN** the error names the path of the kept stream only with the flag

Tests of this scenario: `an_image_error_names_the_kept_stream_only_with_the_flag`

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
The kit driver SHALL save the packed stream and its sidecar in the backup folder that the command gives: by default a new private folder (mode 0700 on Unix) in the system temporary folder, removed by the explicit call at the end of the run; with `--keep-packed` the product's kit backup folder, and both files stay with mode 0600.

Tests: `a_good_read_writes_the_image_and_leaves_no_packed_stream`, `json_has_exactly_the_members_and_keep_packed_keeps_both_files`

#### Scenario: Private folder
- **WHEN** a run ends without the flag, good or not
- **THEN** no packed stream, sidecar or private folder is left, and the private folder had mode 0700 while the driver ran

Tests of this scenario: `the_private_folder_has_mode_0700_while_the_driver_runs`

#### Scenario: Folder cannot be removed
- **WHEN** the private folder cannot be removed
- **THEN** the image stays and a warning on stderr names the folder

Tests of this scenario: `a_private_folder_that_cannot_be_removed_gives_a_warning_that_names_it_and_out_stays`

#### Scenario: Mode of the kept files
- **WHEN** a run with `--keep-packed` ends with a good read or with an image error, also in a backup folder that existed before with mode 0755
- **THEN** after the driver returns, the command gives mode 0600 to the kept stream and its sidecar on Unix; the kit writes the files with its own default mode, so that mode applies until then, and the kit does not change
- **AND** a warning on stderr names a file whose mode cannot be set

Tests of this scenario: `the_kept_files_have_mode_0600_also_in_a_backup_folder_that_existed_before`, `after_an_image_error_the_kept_stream_has_mode_0600_and_the_error_names_it`

#### Scenario: Readable backup folder
- **WHEN** a run with `--keep-packed` finds a backup folder that existed before and that other users can read
- **THEN** a warning on stderr names the folder; a folder with mode 0700 gives no warning

Tests of this scenario: `the_kept_files_have_mode_0600_also_in_a_backup_folder_that_existed_before`

### Requirement: H6.15 Output file
The command SHALL check OUT (or, with no OUT, the current folder and a default name) and its parent folder before it opens a device, and SHALL NOT overwrite an existing file at any point. The image SHALL be written with mode 0600 on Unix. A failed write SHALL fail the run and leave no partial OUT of this run; if the removal fails, the error SHALL say so.

Tests: `an_existing_out_and_a_usage_error_open_no_device`, `a_file_that_appears_at_out_during_the_run_is_kept_and_the_run_fails`

#### Scenario: Existing OUT
- **WHEN** OUT exists
- **THEN** the run exits non-zero, the opener records no open call and the file keeps its bytes

#### Scenario: Parent folder
- **WHEN** the parent folder of OUT does not exist, is a file, or (on Unix) has no write permission; a relative OUT with no folder part uses the current folder
- **THEN** the run ends with an error that says the folder does not exist, is not a folder, or cannot take a new file; the opener records no open call and the folder holds no new entry

Tests of this scenario: `a_parent_folder_that_is_missing_or_a_file_opens_no_device`, `a_parent_folder_that_cannot_take_a_new_file_opens_no_device`, `a_relative_out_with_no_folder_part_uses_the_current_folder`

#### Scenario: Default name
- **WHEN** `radio-read` runs with no OUT
- **THEN** the current folder gets the check of the parent folder of OUT before a device is opened, and MODEL is the radio name of H13.21 without the brand word, or the model text for a radio with no such name, with every character removed that is not an ASCII letter, a digit or a hyphen, at most 32 characters, and `radio` when nothing stays
- **AND** the name is chosen after the identify and the series and status checks and before the read device is opened; it is `<MODEL>.img`, then `<MODEL>_2.img` up to `<MODEL>_99.img`, and a name with any entry, also a dangling symbolic link, is skipped
- **AND** the file is created exclusively, without following a symbolic link, and a tracked rule of the repository ignores `*.img`
- **AND** the image is saved as `<MODEL>.img` in the current folder with mode 0600, a name with an entry (also a dangling symbolic link, which is not followed) gives `<MODEL>_2.img` and so on, and a file that appears at the chosen name before the write is kept and the next free name is used
- **AND** the device is opened as often as with an OUT, and a current folder that cannot take a new file opens no device

Tests of this scenario: `a_read_with_no_out_saves_to_the_default_name_in_the_current_folder`, `a_default_name_that_is_taken_is_skipped`, `a_dangling_link_at_the_default_name_is_not_followed`, `a_file_that_appears_at_the_chosen_name_is_kept_and_the_next_name_is_used`, `a_current_folder_that_cannot_take_a_new_file_opens_no_device`, `the_default_model_name_is_cleaned`, `the_hook_of_the_checked_entry_gets_the_identity_and_can_only_refuse`

#### Scenario: All default names taken
- **WHEN** `<MODEL>.img` to `<MODEL>_99.img` all exist
- **THEN** the run is refused before the read starts and no file changes; if a race takes all names after the read, the run fails and saves no image, and with `--keep-packed` the error names the packed stream

Tests of this scenario: `all_default_names_taken_refuses_before_the_read`, `all_names_taken_after_the_read_fails_and_names_the_kept_stream_only_with_the_flag`

#### Scenario: File appears during the run
- **WHEN** a file appears at OUT after the check and before the write
- **THEN** the run exits non-zero and the file keeps its bytes

Tests of this scenario: `a_file_that_appears_at_out_during_the_run_is_kept_and_the_run_fails`

#### Scenario: Failed write
- **WHEN** the image cannot be written, with the flag
- **THEN** the run exits non-zero and the error names the place of the packed stream, and without the flag it names no stream path
- **AND** a write that fails after some bytes leaves no file at OUT

Tests of this scenario: `a_file_that_appears_at_out_during_the_run_is_kept_and_the_run_fails`, `a_write_that_fails_after_some_bytes_leaves_no_file_at_out`

#### Scenario: Partial file stays
- **WHEN** the write fails and the removal of the partial file also fails
- **THEN** the error names the path of OUT and says that an incomplete file that can hold keys stays, and the run exits non-zero; when the removal works the error does not say this

Tests of this scenario: `a_partial_file_that_cannot_be_removed_is_named_in_the_error`

### Requirement: H6.16 Interrupt
`radio-read` SHALL declare that it opens a radio and pass `io.interrupt` to the interruptible identify and read entries. Ctrl-C SHALL end the run with the error interrupted at the next progress point and save no file. The help SHALL say that Ctrl-C waits for the radio.

Tests: `an_interrupt_ends_the_run_at_the_next_progress_point`, `ctrl_c_ends_the_run_without_a_file`

#### Scenario: Raised handle
- **WHEN** the handle is raised during identify, at the connect step, while the prepare answer is awaited or at a block
- **THEN** the error is interrupted, one leave frame follows only when enter was sent, and no OUT or packed stream stays

### Requirement: H6.17 Output
After a good read, the text output SHALL be the five lines of H13.4, then `size:`, `saved to:`, with `--keep-packed` only `packed stream kept at:`, and a last line `note:`. `--json` SHALL give one object with exactly the members of H13.4, image_size, layout, image_file and, with `--keep-packed` only, packed_stream.

Tests: see the scenarios

#### Scenario: Members
- **WHEN** a good read runs with and without `--json` and with and without the flag
- **THEN** the text has `size: <size of H13.21>`, `saved to: <path of OUT>` (with no OUT, the bare default file name) and no layout line, and the JSON has image_size (the number of bytes), layout (the layout name of H13.21) and image_file (the same path or name); the packed path shows only with the flag

Tests of this scenario: `a_good_read_writes_the_image_and_leaves_no_packed_stream`, `json_has_exactly_the_members_and_keep_packed_keeps_both_files`, `a_good_read_of_the_listed_model_shows_the_tested_status_and_the_packed_line`

#### Scenario: Note
- **WHEN** a good read ends
- **THEN** the note says `this file can hold passwords, keys and the serial number: keep it private`, and with `--keep-packed` `these files can hold passwords, keys and the serial number: keep them private`; in JSON mode the note goes to stderr

### Requirement: H6.18 No private values
Errors, warnings, progress, logs, debug text and the output SHALL hold no payload byte, no codeplug content, no private identity value, no serial number and no hash of a content, except the kit's file name of the kept stream (see the scenario).

Tests: `errors_hold_no_image_or_stream_text`, `a_good_read_writes_the_image_and_leaves_no_packed_stream`

#### Scenario: Planted pattern
- **WHEN** a good run and each failure run
- **THEN** a pattern of the image does not appear in any output, error or debug text

Tests of this scenario: `a_planted_serial_number_and_key_are_in_no_output_of_the_command`

#### Scenario: Name of the kept stream
- **WHEN** a run gives `--keep-packed`
- **THEN** the output shows the path of the kept stream, and the file name that the kit gives in this path holds the SHA-256 of the stream; this is the one hash that the output can hold, and the owner accepts or refuses it at the merge
- **AND** without `--keep-packed`, no output holds a run of 64 hexadecimal digits

Tests of this scenario: `json_has_exactly_the_members_and_keep_packed_keeps_both_files`, `a_planted_serial_number_and_key_are_in_no_output_of_the_command`

### Requirement: H6.19 Synthetic streams
The synthetic packed streams for the tests SHALL come from a generator in `conformance/stream` with its own MANIFEST, independent of the pack code. It SHALL make streams with an end marker through the standard library (kept as fixed input, because another library version can compress to other bytes) and without one through its own small encoder, and decode each stream of its own encoder with the standard library.

Tests: `every_synthetic_stream_unpacks_to_its_image`

#### Scenario: Regeneration
- **WHEN** `tools/ci.sh` runs
- **THEN** the generator makes the stream folder again, and a missing, extra or changed file shows as a difference

#### Scenario: Stream over the dictionary
- **WHEN** the generator runs
- **THEN** it writes a stream with a match distance over the dictionary size of its header, lists it in the MANIFEST, and checks that the standard library refuses it

Tests of this scenario: `a_match_distance_over_the_dictionary_gives_the_distance_error`

### Requirement: H6.20 Symbol coverage
The streams SHALL together use each symbol type: literal after a match, match, short repeat, all four repeat distances, all three length ranges, short, middle and long distances, and an image larger than the dictionary. An image of about 4.5 MB is made in the test run and not committed. The first conformance comparison of the project checks SHALL leave this folder out.

Tests: `every_synthetic_stream_unpacks_to_its_image`, `an_image_of_4_5_mb_unpacks`

#### Scenario: Show
- **WHEN** `show` opens the OUT of a synthetic read
- **THEN** it exits with 0 and shows the decoded content as for a bare image
