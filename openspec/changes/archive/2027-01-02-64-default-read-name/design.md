## Context

The product needs the model to make the default name, but the identity comes from the pack's identify run, which runs
inside the read entry. A separate identify in the product would open the device a third time.

## Decisions

- The pack's read code gets `read_codeplug_checked`. It runs the same identify, family check and status check as
  `read_codeplug`, then calls a hook with the identity (read-only), and only then opens the read device. The hook can
  only return a refusal. It sees no frame and cannot skip or reorder a check. `read_codeplug` calls it with a hook that
  accepts. A refusal is the new variant `ReadError::Refused`, and the product maps it to the code out-exists.
- The name is chosen in the hook, so a full folder refuses before the read starts. The write creates the file
  exclusively and does not follow a symbolic link. If the chosen name is taken by then, the counter goes on. If a race
  takes all names after the read, the run fails with the all-names-taken message (out-exists, exit 1) and saves no
  image. With `--keep-packed`, the message names the packed stream.
- `saved to:` and `image_file` show the bare name, relative to the current folder.
- A read with no OUT opens the device as often as a read with OUT (twice).
