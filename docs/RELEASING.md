# Releasing hydra

A release is a signed version tag. The workflow builds on the tag and makes a **draft** release. The owner checks
the draft and publishes it. The workflow never creates, moves, signs or deletes a tag, and it never publishes.

The workflow files are `release.yml` (build and draft) and `formula.yml` (Homebrew formula). They are under
`.github/workflows/`, or in `release-staging/` until the owner moves them. `tools/check_release_workflow.py` checks
their structure in `tools/ci.sh`; it reads the folder that has them.

## One-time set-up

1. **Public signing key.** Add the owner's public SSH signing key to `.github/allowed_signers` on the default branch,
   in allowed-signers format, one line:
   `owner namespaces="git" ssh-ed25519 AAAA...`. The gate reads the file from the default branch. While the file
   is missing or empty, the gate fails and no build runs.
2. **Tap secret.** Create the repository secret `HOMEBREW_TAP_TOKEN`: a token with write access to the tap
   repository, and the repository variable `HOMEBREW_TAP_REPO`: the tap as `owner/name`. Only the formula job reads it. While the secret is missing, only the formula job fails.
3. **Workflow files.** If they are in `release-staging/`, move `release.yml` and `formula.yml` to
   `.github/workflows/`. Then `release-staging/` is empty and can go.
4. **Git signing.** Git signs tags with SSH: `git config gpg.format ssh` and `git config user.signingkey <key file>`.

## Steps for each release

1. Set `version` in `[workspace.package]` of `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and merge the
   change through a pull request.
2. Sign and push the tag from the merged commit. The tag name is `v` and the version:

   ```sh
   git tag -s -m "hydra 0.1.0" v0.1.0
   git push origin v0.1.0
   ```

3. Wait for the `Release` workflow. The `gate` job checks the tag signature, the version, the dist configuration and
   `tools/ci.sh` before any build.
4. Check the draft release. It has four archives (aarch64 and x86_64, macOS and Linux), `SHA256SUMS` and
   `hydra.rb`. Download them and run `sha256sum -c SHA256SUMS`.
5. Publish the draft. This starts the `Formula` workflow, which pushes `hydra.rb` to the tap.

The attestation job skips the attestation with a note in its job summary while the repository is private.

## Cost

macOS runner minutes cost more than Linux minutes on a private repository. Tag only a version that is ready, so full
runs stay few.

## Linux ARM runner

`aarch64-unknown-linux-gnu` builds on the native runner label `ubuntu-22.04-arm`, not with cross compilation. If the
repository has no such runner, the `build` job for this target waits and does not start. Fallback:

1. Remove the entry with the label `ubuntu-22.04-arm` from the matrix in `release.yml`. Change the ARM rule in
   `tools/check_release_workflow.py` in the same commit, or its check fails.
2. Build the archive on any Linux ARM machine with the pinned dist version
   (`dist build --tag vX.Y.Z --artifacts=local --target aarch64-unknown-linux-gnu`), and add
   `target/distrib/hydra-aarch64-unknown-linux-gnu.tar.xz` to the draft release by hand.
3. Add its line to `SHA256SUMS` (`sha256sum hydra-*.tar.xz > SHA256SUMS`, over all four archives).

## dist

The pinned dist version is in `dist-workspace.toml` and in `DIST_VERSION` of `release.yml`; both must match.
`release.yml` is hand-edited and listed in `allow-dirty`: the dist `host` step would publish the release, so the
workflow does not use it. The gate runs `dist generate` and fails, naming the changed files, when a generated file is
out of date. A change of the dist version is its own commit. After the change, run `dist generate` and update the
action SHAs in `github-action-commits` and in `release.yml`.
