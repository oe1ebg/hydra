# AGENTS.md

Guidance for AI coding agents (Claude Code and others) working in this repository.

## What this is

hydra is the Hytera product of the rigpack kit. It uses rigpack from its first line: it adds Hytera radios
as rigpack packs (Rust crates linked at compile time) and builds no second copy of a kit layer.

- Kit: `oe1ebg/rigpack`, used as a git dependency pinned to one commit, named once in `Cargo.toml`
  (`[workspace.dependencies]`). The pin moves to a release tag when the kit has one with its 1.x schemas.
  A pin change is its own commit.
- First goal: one read of a real Hytera radio through the kit (rigpack SPEC goal G4, a 1.0 condition of rigpack).
  The first radio uses a packet protocol over USB.
- `openspec/specs/` is the authority for scope and requirements, and `openspec/project.md` lists the purpose,
  the safety rules, the stages and the capabilities. See "Specifications (OpenSpec)".

## Specifications (OpenSpec)

- `openspec/specs/<capability>/spec.md` says what hydra does now. `openspec/changes/<name>/` holds one planned change.
  `openspec/config.yaml` holds the writing rules for each artifact.
- The rules in this file override every spec, design and task.
- A change of behaviour follows this cycle in one pull request:
  1. Read the specs of the area: `just spec list --specs`, `just spec show <capability>`.
  2. Propose: write `proposal.md`, the delta specs, `design.md` if there is a decision, and `tasks.md`.
     Then stop. The owner approves the plan before any code.
  3. Apply: implement the tasks, add the tests, tick the tasks.
  4. Archive: this merges the delta specs into `openspec/specs/`. Run `just spec-validate` before and after it.
- In a factory run, the owner's review of the run's specification is the approval of step 2. The run then
  writes the change, implements it and archives it in one pull request.
- Each requirement title starts with its ID (`openspec/project.md`, "Requirement IDs").
- A change that alters no behaviour (refactor, tooling, CI, docs) needs no OpenSpec change.
- Decisions are in the `design.md` of their change. `openspec/changes/archive/` is the decision log: never edit it.
- The skills `openspec-*` run these steps. Where a skill says `openspec <args>`, run `just spec <args>`: the CLI is
  pinned in `tools/openspec/` and is not on the PATH.
- `.agents/skills/openspec*` is generated and `.claude/skills/` links to it. Do not edit either. To upgrade, change the
  version in `tools/openspec/`, update its lock file and run `just spec update`, as one commit.

## Working rules

### Kit boundary

- A gap in rigpack is a rigpack issue, written in rigpack's generic words, without radio names or facts.
  hydra never works around the kit with its own copy of a layer.
- rigpack's rules for packs apply: `docs/PACKS.md` and `docs/SAFETY.md` in rigpack.

### The oracle

- The owner keeps private reference material for Hytera radios: the **oracle**. Its location is in the
  git-ignored `.local/` brief.
- It is consulted, never referenced: no tracked file names it, its paths, its file or tool names, its document
  titles or its session or capture identifiers, and no tracked file quotes it. Facts learnt from it are written
  here in this repository's own words with a generic source kind.
- Never run uv, python, git or a build inside an oracle tree. Oracle checks run from a scratch directory.
- A deny-list check of every staged diff blocks names and paths from the brief: `tools/check_deny_list.py`,
  run by the pre-commit hook (`uvx pre-commit install`) with the list in `HYDRA_DENY_LIST`.

### Radio safety

- Every frame goes through the rigpack gate. The read path admits only the pack's read allowlist.
- Every live session against a real radio needs the owner's go in that session. CI never talks to a radio.
- No write path before the owner decides it. Dry run is the default.

### Data policy

Never commit real codeplugs, radio images, captures, vendor installers, binaries, manuals, anything extracted
from them, or anything from the oracle. Test data is synthetic and generated.

### Factory

- The work on this project is done by factory runs that start from labelled issues. The descriptor is
  `.archon/factory.json`. An interactive session changes only tooling, and only when the owner asks.
- `tools/ci.sh` (`just ci`) runs every check. Run it before you say that a change is done.
- An issue holds every fact its change needs. Facts from the oracle come through the factory's oracle desk.

### Commits

- Conventional Commits. The owner merges; no agent merges or enables auto-merge.
- In an interactive session: ask before you commit, push or open a PR. Never bypass hooks with `--no-verify`.
- The repository is public: issues, pull requests and commits are for everyone to read. Put no session link and no private
  data in them. No release is published without the owner's explicit go.
