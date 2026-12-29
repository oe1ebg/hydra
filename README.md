# hydra

A programming tool for Hytera radios, built on the [rigpack](https://github.com/oe1ebg/rigpack) kit.

rigpack supplies the radio-neutral layers: field codec, lossless documents, check framework, protocol machines,
the safety gate, transports, bindings, CLI, MCP server and UI. hydra supplies the Hytera facts and the
Hytera-specific code as rigpack packs.

Status: started 2026-12-11. The first goal is one read of a real radio through the kit (rigpack SPEC, goal G4).
The specifications are in `openspec/`, managed with [OpenSpec](https://github.com/Fission-AI/OpenSpec);
`openspec/project.md` lists the planned capabilities. `just` lists the commands and `just ci` runs every check.

Licence: MIT, see `LICENSE`.

## Usage

`hydra radio-info` reads the identity of the connected radio and shows four values: the model, the firmware, the
family and the model status. It sends six read-only identity frames through the kit's gate, enters no read mode and
writes nothing. The firmware is "not known" and one model is listed as "verified" and every other model is "unknown". No model has a write allowance.
Connect one radio, then run:

```sh
cargo run -p hydra -- radio-info          # four text lines
cargo run -p hydra -- --json radio-info   # one JSON object
```

After a failed run or Ctrl-C, disconnect the radio or switch it off and on before the next run. An old answer can stay
in the radio and make the next runs fail too. The program sends no frame that ends the connection, so it leaves the
radio connected after every run, also after a good one.

`hydra radio-read OUT` reads the codeplug of a connected radio of the first family and writes the bare image to the new
file OUT. It never overwrites a file. The verified model needs no flag. A model that is unverified or unknown is read only with `--allow-untested-model`.
The packed stream is kept only with `--keep-packed`. The image and the stream can hold passwords, keys and the serial
number: keep them private. Ctrl-C waits for the radio, then ends the run. The command sends the ten read-only frames of
the read allowlist and writes nothing to the radio. It needs the owner's go in each session with a real radio.

```sh
cargo run -p hydra -- radio-read codeplug.img                         # the verified model
cargo run -p hydra -- radio-read codeplug.img --allow-untested-model  # an unverified or unknown model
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

`hydra --help` lists the commands. A session with a real radio needs the owner's go.
