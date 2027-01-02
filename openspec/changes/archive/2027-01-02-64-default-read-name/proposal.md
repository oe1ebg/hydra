## Why

`hydra radio-read` needs an OUT argument. A user who only wants the image has to invent a file name.

## What Changes

- OUT of `radio-read` is optional (H13.19). An extra argument or an unknown option stays a usage error.
- With no OUT, the image goes to `<MODEL>.img` in the current folder, or to `<MODEL>_2.img` up to `<MODEL>_99.img`
  when a name is taken. MODEL is the radio name without the brand word, cleaned. No file is overwritten (H6.15).
- `saved to:` and `image_file` show the chosen bare file name (H6.17).
- All 99 names taken: the run is refused before the read starts, with the code out-exists and exit 1 (H13.24).
- The help and the README say it (H13.23, H13.25). A tracked rule ignores `*.img`.
- The pack's read code gets a public entry with a hook that gets the identity and can only refuse. `read_codeplug`
  stays as it is. The protocol code is not touched.

Closes #64.
