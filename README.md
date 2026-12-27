# hydra

A programming tool for Hytera radios, built on the [rigpack](https://github.com/oe1ebg/rigpack) kit.

rigpack supplies the radio-neutral layers: field codec, lossless documents, check framework, protocol machines,
the safety gate, transports, bindings, CLI, MCP server and UI. hydra supplies the Hytera facts and the
Hytera-specific code as rigpack packs.

Status: started 2026-12-11. The first goal is one read of a real radio through the kit (rigpack SPEC, goal G4).
The specifications are in `openspec/`, managed with [OpenSpec](https://github.com/Fission-AI/OpenSpec);
`openspec/project.md` lists the planned capabilities. `just` lists the commands and `just ci` runs every check.

Licence: MIT, see `LICENSE`.
