## MODIFIED Requirements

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
