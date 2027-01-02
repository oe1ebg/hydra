# hydra

A programming tool for Hytera radios, built on the [rigpack](https://github.com/oe1ebg/rigpack) kit.

rigpack supplies the radio-neutral layers: field codec, lossless documents, check framework, protocol machines,
the safety gate, transports, bindings, CLI, MCP server and UI. hydra supplies the Hytera facts and the
Hytera-specific code as rigpack packs.

Status: early, started 2026-12-11. hydra reads the codeplug of two tested models and shows it. It writes to no radio.
The specifications are in `openspec/`, managed with [OpenSpec](https://github.com/Fission-AI/OpenSpec);
`openspec/project.md` lists the planned capabilities. `just` lists the commands and `just ci` runs every check.

Licence: MIT, see `LICENSE`. Each archive holds `THIRD-PARTY-NOTICES.txt` with the licences of the third-party crates in the program.

## Install

There is no release yet. After the first release, install the `hydra` program in one of these ways. The builds are for
macOS on ARM (aarch64), and for Linux on ARM (aarch64) and on Intel (x86_64). There is no build for a Mac with Intel.

Homebrew:

```sh
brew install oe1ebg/tap/hydra-radio
```

Archive: download the archive for your system and `SHA256SUMS` from the release page, then check the archive. The
check fails for an archive that you did not download: add `--ignore-missing` to check only the files that you have.

```sh
sha256sum -c SHA256SUMS                    # on macOS: shasum -a 256 -c SHA256SUMS
tar -xf hydra-aarch64-apple-darwin.tar.xz  # the name depends on your system
```

The program is not notarised. After a download with a browser, macOS blocks it. Remove the quarantine flag once:

```sh
xattr -d com.apple.quarantine ./hydra
```

The release steps of the owner are in `docs/RELEASING.md`.

## Usage

`hydra radio-info` shows the connected radio in five lines: the radio, the model text, the series, the firmware and
the status. It sends six read-only identity frames through the kit's gate, enters no read mode and writes nothing.
The firmware is "not known". Two models are "tested with hydra": the HP785 (`HP785-000G0000-MB00DC-Uv-0-G`, tested on macOS) and the HM785
(`HM785-000G000D-0B00DC-Uv-H-K`, tested on Linux). Every other model is "not tested with hydra yet".
No model has a write allowance. Connect one radio, then run:

```sh
cargo run -p hydra -- radio-info          # five text lines
cargo run -p hydra -- --json radio-info   # one JSON object
```

```text
radio: Hytera HP785
model text: HP785-000G0000-MB00DC-Uv-0-G
series: HP7/HM7
firmware: not known
status: tested with hydra
```

After a failed run or Ctrl-C of `radio-info`, disconnect the radio or switch it off and on before the next run. An old
answer can stay in the radio and make the next runs fail too. The program sends no frame that ends the connection, so it
leaves the radio connected after every run, also after a good one.

`hydra radio-read [OUT]` reads the codeplug of a connected radio of the series HP7/HM7 and saves it to the new file OUT.
With no OUT, it saves to `<MODEL>.img` in the current folder (for example `HP785.img`), or to `<MODEL>_2.img` up to
`<MODEL>_99.img` when a name is taken. It never overwrites a file. A model that is tested with hydra needs no flag. A model that is not tested with hydra yet
is read only with `--allow-untested-model`. The packed stream is kept only with `--keep-packed`. The files can hold
passwords, keys and the serial number: keep them private. Ctrl-C waits for the radio, then stops the read. After Ctrl-C,
follow the message of the program: either "The radio can be used normally." or "Switch the radio off and on before you
use it again." The command sends the ten read-only frames of the read allowlist and writes nothing to the radio.

```sh
cargo run -p hydra -- radio-read                                      # a model that is tested with hydra, default file name
cargo run -p hydra -- radio-read codeplug.img                         # the same, with a file name of your choice
cargo run -p hydra -- radio-read codeplug.img --allow-untested-model  # a model that is not tested with hydra yet
```

```text
radio: Hytera HP785
model text: HP785-000G0000-MB00DC-Uv-0-G
series: HP7/HM7
firmware: not known
status: tested with hydra
size: 4.6 MB (4584421 bytes)
saved to: codeplug.img
note: this file can hold passwords, keys and the serial number: keep it private
```

An error has a message that says what happened and what to do next. A line `detail:` follows with the kit's text, and
in JSON the member `detail` holds it. The error code and the exit code do not change.

```text
error: No supported Hytera radio found. Switch the radio on and connect it by USB.
detail: io: device-not-found: no USB device 238b:0a11 after 1 search(es)
```

`hydra show FILE` shows the decoded codeplug of a vendor file or a saved image. It reads the file only: it opens no
radio, sends no frame and writes nothing. The output is for you by default and holds names and contacts. `--shared`
makes output for another person, with no names, numbers or contacts. Hidden values stay hidden, and unknown bytes show
their place and length only. There is no option that shows them.

```sh
cargo run -p hydra -- show codeplug.rcdb            # text: the facts of the file, the layout, the tables, the nodes
cargo run -p hydra -- --json show codeplug.rcdb     # one JSON object with the members file and codeplug
cargo run -p hydra -- show --shared codeplug.rcdb   # text for another person
```

So far the decoded tables hold the names, the channel fields (frequencies, tones, power, colour code, slot, transmit contact and more), the contact fields (call type, call ID, phone number) and the zones with their members.
The text marks a hidden value with `[hidden]` and a fact that no real radio has confirmed with the word `unconfirmed`.
The local JSON also holds the names of deleted entries and the bytes after the end of a name. Local output is private:
share only the output of `--shared`.

A file over 64 MiB, a folder and a named pipe are refused with exit code 1.

`hydra --help` lists the commands.

## Web app

The page is on the GitHub Pages site of this repository. Find its link in the About box of the repository on GitHub or
under Deployments. Choose a codeplug file or an image that
`hydra radio-read` saved. The page shows the file facts, the layout, the findings of the file and the decoded tables:
digital channels, analog channels, contacts and zones. It starts in the local view, which holds names and contacts and is
private. The switch "For another person" shows the shared view: names, numbers and contacts are left out, and the tables
are left out too. Hidden values stay hidden in both views, and unknown bytes show their place and length.

The file stays in your browser: the page sends it nowhere. The page does not connect to a radio and has no function
that writes. It is built from `web/app` (`just web-build`). The Pages workflow publishes it to the branch `gh-pages`.
The site has an index with a link to each entry: `main/` (the page of the default branch), `pr/N/` (the preview of
pull request N, removed when the pull request closes) and `release/TAG/` (the page of a published release).

## Linux

On Linux, your user needs access to the USB device of the radio. A device permission rule gives it. The rule gives
access to the user at the seat: it needs no group, and hydra needs no root.
It is tested on Linux (Debian 13, x86_64) with one HM785, product id 0x0A11. Product id 0x0A12 is not tested.

1. Print the rule with `hydra udev-rule`, or copy the file `70-hydra.rules` from the archive. The command only prints
   and writes no file.
2. Put the rule into `/etc/udev/rules.d/` with the same file name, for example
   `hydra udev-rule | sudo tee /etc/udev/rules.d/70-hydra.rules`. You must keep the file name `70-hydra.rules`: a rule
   file with a later name can undo the access.
3. Reload the rules with `sudo udevadm control --reload-rules`.
4. Run `sudo udevadm trigger`, or disconnect the radio and connect it again.
5. Check the access with `hydra radio-info`.
