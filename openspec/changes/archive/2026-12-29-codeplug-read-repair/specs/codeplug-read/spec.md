## MODIFIED Requirements

### Requirement: H6.1 Start rule
The read SHALL start only after an identify run that gives a model text of the first family. The family SHALL come from the declared patterns only; no option and no environment variable changes it. The model access SHALL report read as allowed exactly for first-family model texts and write as not allowed for every model.

Tests: `the_status_and_the_family_decide_before_the_read`, `only_first_family_texts_have_the_read_allowance`, `the_status_gives_no_allowance`

#### Scenario: Family not first
- **WHEN** the identify run gives a model text that is not of the first family, also with the flag
- **THEN** the run ends with an error that names the family, the fake USB records no enter frame and no second open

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
The command SHALL check OUT and its parent folder before it opens a device. An existing file at OUT SHALL NOT be overwritten at any point. The image SHALL be written with mode 0600 on Unix. A failed write SHALL fail the run, and no partial OUT that this run created SHALL stay; if the removal fails, the error SHALL say so.

Tests: `an_existing_out_and_a_usage_error_open_no_device`, `a_file_that_appears_at_out_during_the_run_is_kept_and_the_run_fails`

#### Scenario: Existing OUT
- **WHEN** OUT exists
- **THEN** the run exits non-zero, the opener records no open call and the file keeps its bytes

#### Scenario: Parent folder
- **WHEN** the parent folder of OUT does not exist, is a file, or (on Unix) has no write permission; a relative OUT with no folder part uses the current folder
- **THEN** the run ends with an error that says the folder does not exist, is not a folder, or cannot take a new file; the opener records no open call and the folder holds no new entry

Tests of this scenario: `a_parent_folder_that_is_missing_or_a_file_opens_no_device`, `a_parent_folder_that_cannot_take_a_new_file_opens_no_device`, `a_relative_out_with_no_folder_part_uses_the_current_folder`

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
