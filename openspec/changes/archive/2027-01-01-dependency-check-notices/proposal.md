## Why

Nothing checks the licences, the advisories or the sources of the dependencies, and the release archives hold no
notice of the third-party licences. The program links 140 crates; their licences ask for the notice.

## What Changes

- `deny.toml` sets the rules for `cargo deny check`: licence list, advisories, bans and sources (crates.io and the kit only).
- `tools/ci.sh` runs `cargo deny check` at a pinned version. Without cargo-deny it skips with a note. With another
  version it warns and runs the check. The release gate installs the pinned version and always runs the check.
- `tools/notices.py` generates `THIRD-PARTY-NOTICES.txt` from `cargo metadata` for the three release targets. The
  file is tracked. `tools/ci.sh` fails when it is out of date, and checks that it names every crate of `cargo tree`.
- dist puts the file in each archive, and `tools/check_dist_plan.py` requires it.

## Out of scope

- The PR check workflow, the action-pin hook and the secret scan.
- Any change of a dependency, a version or a tag.

## rigpack layers

None.

## Capabilities

### Modified Capabilities

- `repository-tooling`: H1.6 (dependency check) and H1.7 (licence notices).
