#!/usr/bin/env bash
# Checks that a version tag is an annotated tag signed with the owner's key.
# Usage: verify-release-tag.sh TAG [KEY_FILE]
#   KEY_FILE   the public key file in allowed-signers format (default .github/allowed_signers).
#   KEY_REF    when set, the key file is read from this git ref (the release gate uses the default branch).
# It fails closed: a missing or empty key file stops it. The owner adds the file (docs/RELEASING.md).
set -euo pipefail

tag="${1:?usage: verify-release-tag.sh TAG [KEY_FILE]}"
key_file="${2:-.github/allowed_signers}"

fail() {
    echo "::error::$*" >&2
    exit 1
}

signers="$(mktemp "${TMPDIR:-/tmp}/signers.XXXXXX")"
trap 'rm -f "$signers"' EXIT
if [ -n "${KEY_REF:-}" ]; then
    git show "${KEY_REF}:${key_file}" > "$signers" 2>/dev/null || true
else
    cp "$key_file" "$signers" 2>/dev/null || true
fi
if ! grep -q '[^[:space:]]' "$signers"; then
    fail "The public signing key file ${key_file} is missing or empty. The owner adds it to the default branch (see docs/RELEASING.md)."
fi

git rev-parse -q --verify "refs/tags/${tag}" > /dev/null || fail "The tag ${tag} does not exist."
if [ "$(git cat-file -t "refs/tags/${tag}")" != "tag" ]; then
    fail "The tag ${tag} is a lightweight tag. Release tags are annotated and signed."
fi

if ! out="$(git -c gpg.format=ssh -c "gpg.ssh.allowedSignersFile=${signers}" verify-tag "$tag" 2>&1)"; then
    if printf '%s' "$out" | grep -qi 'no signature'; then
        fail "The tag ${tag} is not signed."
    fi
    fail "The tag ${tag} is not signed with the key in ${key_file}."
fi
echo "The tag ${tag} is signed with the key in ${key_file}."
