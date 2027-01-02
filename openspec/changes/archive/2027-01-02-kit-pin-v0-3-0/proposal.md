## Why

The kit has a release tag, v0.3.0. The pin moves from a commit to that tag (part of #53). The kit closed the gap in
`capture export` before the tag, so the product no longer records it.

## What Changes

- Every kit crate and both kit JS packages move to the commit of the tag v0.3.0 (H13.1). One commit for all.
- The pack implements the kit's new required method `spec` of `DriverPack`. It returns the spec that `model_access`
  already reads. No frame, allowlist entry, step, timing or gate changes (S1). The kit's new status check refuses only
  a status from `model_access` that is better than the status in the version dictionary. Both come from the same spec,
  so no model changes its status or its read allowance.
- H13.3 and the Purpose of product-cli no longer record a gap in `capture export`. A new test plants a pattern in a
  file that is not a capture and runs `capture export` over the command line and over MCP. The pattern is in no output.
- `THIRD-PARTY-NOTICES.txt` is regenerated.

Out of scope: a real radio, README.md, the dependency policy, the protocol declaration.
The rigpack layers used are the same as before: codec, io, cli, spec and proto. No kit gap is open.

Closes #66.
