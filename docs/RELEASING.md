# Releasing hydra

A release is a signed version tag. The workflow builds on the tag and makes a **draft** release. The owner checks
the draft and publishes it. The workflow never creates, moves, signs or deletes a tag, and it never publishes.

The workflow files in `.github/workflows/` are `release.yml` (build and draft) and `formula.yml` (Homebrew formula).
`tools/check_release_workflow.py` checks their structure in `tools/ci.sh`. The Homebrew formula is named `hydra-radio`,
because homebrew-core has another program as `hydra`. The command, the archives and the package are named `hydra`.

## One-time set-up

1. **Public signing key.** The owner's public SSH signing key is in `.github/allowed_signers`, in allowed-signers
   format (see `ssh-keygen(1)`, section ALLOWED SIGNERS). To change the key, edit the file. One line for each key:

   Write one word as the principal, then `namespaces="git"`, then the first two fields of the `.pub` file, unchanged. A hardware key works; the first field of its `.pub` file starts with `sk-`. Add only the key that signs releases: the gate accepts every key in this file.

   The gate reads the file from the default
   branch, never from the tag. **While the file is missing or empty on the default branch, the gate stops every
   tag** and no build runs.
2. **Tap secret.** The owner creates the repository secret `HOMEBREW_TAP_TOKEN`: a fine-grained token for the
   tap repository only, with the permission Contents: read and write. Only the formula job reads it. While the secret
   is missing, only the formula job fails. The repository variable `HOMEBREW_TAP_REPO` names the tap and is set.
3. **Git signing.** Git signs tags with SSH: `git config gpg.format ssh` and `git config user.signingkey <key file>`.

## Steps for each release

1. Set `version` in `[workspace.package]` of `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and merge the
   change through a pull request.
2. Sign and push the tag from the merged commit. The tag name is `v` and the version:

   ```sh
   git tag -s -m "hydra 0.1.0" v0.1.0
   git push origin v0.1.0
   ```

3. Wait for the `Release` workflow. Before any build, the `gate` job checks:
   - the tag: an SSH signature that the key file `.github/allowed_signers` on the default branch verifies (an
     OpenPGP signature fails whatever keys exist); the tag name inside the tag object is the pushed name; the commit
     of the tag is the commit of the push event (`GITHUB_SHA`); that commit is merged into the default branch
     (`.github/scripts/verify-release-tag.sh`);
   - the dist plan: `dist plan --tag` must list exactly the three archives `hydra-<target>.tar.xz` and the
     installer `hydra-radio.rb`, for the pushed tag (`tools/check_dist_plan.py`);
   - the dist profile: `cargo build --profile dist --locked` builds the program once;
   - the dependencies: the pinned `cargo-deny` check (`cargo deny --locked check`, rules in `deny.toml`); each archive
     holds `THIRD-PARTY-NOTICES.txt`, which you regenerate with `just notices` when `Cargo.lock` changes;
   - `tools/ci.sh`.

   The build, formula-build and draft-release jobs check out exactly the commit of the push event.
   The `formula-build` job builds `hydra-radio.rb` with read access only and passes it on as an artifact. The
   `draft-release` job runs no dist and no installer; only its step "Create the draft release" has a token.
4. Check the draft release. It has three archives (macOS aarch64, Linux aarch64 and x86_64), `SHA256SUMS` and
   `hydra-radio.rb`. Download them and run `sha256sum -c SHA256SUMS`.
5. Publish the draft. This starts the `Formula` workflow, which pushes `hydra-radio.rb` to the tap. Only a stable release
   updates the formula: a release marked as a prerelease, or a tag with a part after the patch number (for example
   `v1.0.0-rc.1`), does not. The workflow writes a note in its job summary.

The attestation job skips the attestation with a note in its job summary while the repository is private.

**After a faulty release**, publish a new version. Never change a published release or its tag. A prerelease keeps its
prerelease mark: if you remove the mark later, the `Formula` workflow does not start and the formula stays old.

A second run of the workflow for the same tag makes a second draft release. The owner deletes the extra draft.

## Release page

The Pages workflow adds the page of a release as `release/TAG/` on the branch `gh-pages` when the owner publishes the
release. A draft gets no page, and an existing page is never rebuilt or replaced. A tag without `web/app` gets no page.
Only the newest three releases keep a page: the daily run removes the older ones.

## Cost

macOS runner minutes cost more than Linux minutes on a private repository. One of the three builds runs on macOS. Tag
only a version that is ready, so full runs stay few.

## Runners

The build matrix has three targets and three runner labels:

| Target | Runner label |
| --- | --- |
| `aarch64-apple-darwin` | `macos-15` |
| `aarch64-unknown-linux-gnu` | `ubuntu-22.04-arm` |
| `x86_64-unknown-linux-gnu` | `ubuntu-22.04` |

`tools/check_release_workflow.py` refuses any other target or label. GitHub retires labels over time: check the
labels against the list of hosted runners in the README of `github.com/actions/runner-images` before each tag.

`aarch64-unknown-linux-gnu` builds on the native runner label `ubuntu-22.04-arm`, not with cross compilation. If the
repository has no such runner, the `build` job for this target waits and does not start. Fallback:

1. Remove the entry with the label `ubuntu-22.04-arm` from the matrix in `release.yml`. Change the `RUNNERS` table in
   `tools/check_release_workflow.py` in the same commit, or its check fails.
2. Build the archive on any Linux ARM machine with the pinned dist version
   (`dist build --tag vX.Y.Z --artifacts=local --target aarch64-unknown-linux-gnu`), and add
   `target/distrib/hydra-aarch64-unknown-linux-gnu.tar.xz` to the draft release by hand.
3. Add its line to `SHA256SUMS` (`sha256sum hydra-*.tar.xz > SHA256SUMS`, over all three archives).

## dist

The pinned dist version is 0.34.0. It is in `dist-workspace.toml` (`cargo-dist-version`) and in `DIST_VERSION` of
`release.yml`; the checker fails when they differ. `release.yml` is hand-edited and listed in `allow-dirty`: the
dist `host` step would publish the release, so the workflow does not use it. The gate does not regenerate or compare
generated CI files. It runs `dist plan --tag "$TAG" --output-format=json` and pipes the plan into
`tools/check_dist_plan.py --tag "$TAG"`. `tools/ci.sh` runs the same check without a tag when dist is installed.

The program is built with the cargo profile `dist` (`[profile.dist]` in the root `Cargo.toml`: it inherits `release`
and sets thin LTO). A change of the dist version is its own commit. After the change, update the action SHAs in
`github-action-commits` and in `release.yml`.

## What only the first real release proves

The checks above read text and synthetic data. Only the first tag shows:

- that the three runner labels exist and start;
- that the JSON output of `dist plan` has the shape that `tools/check_dist_plan.py` reads;
- that the build with the dist profile works on each of the three runners;
- that the draft release has the three archives, `SHA256SUMS` and `hydra-radio.rb`, and stays a draft;
- that the formula push to the tap works after the owner publishes.
