## Why

The first family's codeplug read uses a two-layer packet protocol with a prepare step. Before any pack code
exists, we need to know which parts of the pinned kit fit this read and which parts do not. A wrong guess
costs a pack that works around the kit, and AGENTS.md forbids that.

## What changes

This change is a spike. It adds one design note that answers four questions about the fit of the read into the
pinned kit. Each answer cites kit files at the pinned commit. For each gap, the note gives the text of a kit issue.

The change has no behaviour. It sets `skip_specs`: it adds and alters no requirement, so it has no delta specs.

## Rigpack layers examined

- The machines (`prepared_read`, `Machine`, `Flow`) and the gate (matchers, layouts, refinements) of `rigpack-proto`.
- The driver of `rigpack-io` (the expected identity, the read modes, the retry rule).

## Out of scope

- No pack code and no frames.
- No change of the kit pin, of a manifest or of the lock file.
- No filing of kit issues. Filing is the owner's step.
- No live session against a radio.
