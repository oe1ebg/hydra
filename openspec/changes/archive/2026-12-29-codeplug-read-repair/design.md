## Context

The review of the change `codeplug-read` found open points. Most are text and test points. Three need a decision.

## Decisions

1. **Archived design.** AGENTS.md says that the archive is never edited, so the corrected source kinds are in the Purpose
   of `openspec/specs/codeplug-read/spec.md` and in the section "Source kinds" below. This design corrects the archived
   design of `codeplug-read` (section "Unconfirmed") on these points: the stream facts do not come from synthetic data.
2. **Kept files.** The kit writes the packed stream and its sidecar with its own default mode, so the command sets mode
   0600 after the driver returns, for a good read and for an image error. Until then the kit's default mode applies. This
   order does not change the kit. When the backup folder existed before and other users can read it, the command prints a
   warning that names the folder. When the mode cannot be set, a warning names the file. The time before the mode is set
   is a known limit.
3. **Far-distance test.** The test is in the pack's integration tests, so the decoder file does not change.
4. **Parent folder of OUT.** The command uses the kit's probe of a backup folder (`probe_backup_dir`). The probe makes one
   file and removes it again, so the folder holds no new entry after the check.
5. **Write of OUT.** The write goes through one function that takes the sink and the removal as arguments. The command
   passes the file and `remove_file`. A test passes a sink that fails after some bytes. A partial file that cannot be
   removed is named in the error.

## Source kinds

"Radio" means recorded traffic of a real radio. "Analysis" means analysis of the vendor software or the radio with
nothing observed. "Both" means one radio of each of two models. "Unconfirmed" means that no second source shows the fact.

| Fact | Source kind | Status |
| --- | --- | --- |
| Properties byte 0x5D at offset 0 | radio, both | confirmed |
| Dictionary size at offset 1 | radio, one radio | unconfirmed |
| Size at offset 5 is the length of the unpacked image | radio, both | confirmed |
| The image size sits in the prepare answer (it equalled the size at offset 5 in every read) | radio, both | confirmed |
| Length at offset 9 is the length of the whole stream with its header | radio, one radio | unconfirmed, so a difference is only a warning |
| First body byte 0 | a rule of the LZMA1 format | confirmed |
| The last block ends exactly at the announced stream length | radio, one radio | unconfirmed |
| Model text at 0x3C equals the identity answer | radio, one radio of each model | unconfirmed |
| Module table rule: position at 0xC4 plus 5 bytes for each module is the image length | analysis; fits the image lengths of both models | confirmed by fit only |
| Discard window of 50 ms | design value | not a fact about a radio |

## Unconfirmed

- How a radio ends its packed stream (an inference: no padding).
- A second open without a USB reset: five good second opens on macOS with one radio; not known on other systems or
  radios.
- That the read works without the two requests that H4.1 leaves out (0x0A66, and 0x0201 with index 18). This is an
  inference from analysis, because each recorded read sent them.

## Known limits of the kit

- **No leave frame after a panic.** The kit sends the leave frame after a failure, a timeout, a refusal or an interrupt,
  but not after a panic. The advice is to switch the radio off and on. This change does not work around it.
- **Discard window and an empty packet.** The kit's discard window ends at the first empty packet. Old bytes that follow an
  empty packet are not dropped, and the first old answer can be taken as the connect answer. The test
  `old_bytes_behind_an_empty_packet_at_the_open_still_fail_the_run_and_no_image_is_given` shows the result: the run still
  fails and gives no image, but it fails at the enter step, after the enter frame, so the kit sends one leave frame. A
  fix needs a rigpack issue.

## Frames

The read allowlist is unchanged: ten entries for 0x0A11, six for 0x0A12, an empty write set. The gate of the identify
step has no target, so it admits the enter, prepare and leave frames also for product id 0x0A12; only the fixed identify
machine keeps them away. The test `the_gate_of_the_identify_step_has_no_target_and_only_the_fixed_machine_keeps_the_read_frames_away`
shows both.
