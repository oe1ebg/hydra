# AGENTS.md

Guidance for AI coding agents (Claude Code and others) working in this repository.

## What this is

hydra is the Hytera product of the rigpack kit. It uses rigpack from its first line: it adds Hytera radios
as rigpack packs (Rust crates linked at compile time) and builds no second copy of a kit layer.

- Kit: `oe1ebg/rigpack`, used as a git dependency pinned to the tag `v0.2.0`
  (commit `545a5d1cc482a81ff7ed8321c0b38a1d0d07b8b8`). A pin change is its own commit.
- First goal: one read of a real Hytera radio through the kit (rigpack SPEC goal G4, a 1.0 condition of rigpack).
  The first radio uses a packet protocol over USB.
- `SPEC.md` (to be written) is the authority for scope and requirements. `SPEC.notes.md` is the decision log:
  append to it, never rewrite history.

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
- A deny-list check of every staged diff blocks names and paths from the brief (to be set up with the first
  tooling commit).

### Radio safety

- Every frame goes through the rigpack gate. The read path admits only the pack's read allowlist.
- Every live session against a real radio needs the owner's go in that session. CI never talks to a radio.
- No write path before the owner decides it. Dry run is the default.

### Data policy

Never commit real codeplugs, radio images, captures, vendor installers, binaries, manuals, anything extracted
from them, or anything from the oracle. Test data is synthetic and generated.

### Commits

- Conventional Commits. The owner merges; no agent merges or enables auto-merge.
- In an interactive session: ask before you commit, push or open a PR. Never bypass hooks with `--no-verify`.
- The repository is private. Nothing is published without the owner's explicit go.
