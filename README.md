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
writes nothing. The firmware is "not known" and every model has the status "unknown" until later changes name them.
Connect one radio, then run:

```sh
cargo run -p hydra -- radio-info          # four text lines
cargo run -p hydra -- --json radio-info   # one JSON object
```

`hydra --help` lists the commands. A session with a real radio needs the owner's go.
