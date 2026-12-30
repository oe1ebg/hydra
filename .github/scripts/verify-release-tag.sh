#!/usr/bin/env bash
# Checks the tag of a release push. It passes only when all of these hold:
#   - the tag is an annotated tag with an SSH signature, and the key file on the default branch verifies it;
#   - the name inside the tag object is the pushed name;
#   - the commit of the tag is the commit of the push event (GITHUB_SHA);
#   - that commit is merged into the default branch.
# Usage: verify-release-tag.sh TAG [KEY_FILE]
#   KEY_FILE      the public key file in allowed-signers format (default .github/allowed_signers).
# Environment (both required):
#   GITHUB_SHA    the commit of the push event.
#   DEFAULT_REF   the default branch as a full ref, for example refs/remotes/origin/main. The key file is read
#                 from this ref. A short name is refused: a tag of the same name would replace the branch.
# It fails closed: a missing or empty key file stops it. The owner adds the file (docs/RELEASING.md).
set -euo pipefail

tag="${1:?usage: verify-release-tag.sh TAG [KEY_FILE]}"
key_file="${2:-.github/allowed_signers}"

fail() {
    echo "::error::$*" >&2
    exit 1
}

[ -n "${GITHUB_SHA:-}" ] || fail "GITHUB_SHA is not set or is empty: the commit of the push event is unknown."
[ -n "${DEFAULT_REF:-}" ] || fail "DEFAULT_REF is not set or is empty: the default branch ref is unknown."
case "$DEFAULT_REF" in
    refs/*) ;;
    *) fail "DEFAULT_REF must be a full ref that starts with refs/, not ${DEFAULT_REF}: a short name can be a tag." ;;
esac

signers="$(mktemp "${TMPDIR:-/tmp}/signers.XXXXXX")"
trap 'rm -f "$signers"' EXIT
git show "${DEFAULT_REF}:${key_file}" > "$signers" 2>/dev/null || true
if ! grep -q '[^[:space:]]' "$signers"; then
    fail "The public signing key file ${key_file} is missing or empty on ${DEFAULT_REF}. The owner adds it to the default branch (see docs/RELEASING.md)."
fi

git rev-parse -q --verify "refs/tags/${tag}" > /dev/null || fail "The tag ${tag} does not exist."
if [ "$(git cat-file -t "refs/tags/${tag}")" != "tag" ]; then
    fail "The tag ${tag} is a lightweight tag. Release tags are annotated and signed."
fi

object="$(git cat-file tag "refs/tags/${tag}")"
inner="$(awk '/^$/ { exit } /^tag / { print substr($0, 5); exit }' <<< "$object")"
if [ "$inner" != "$tag" ]; then
    fail "The tag object is named ${inner}, but the pushed tag is ${tag}."
fi

tagged="$(git rev-parse "refs/tags/${tag}^{commit}")"
if [ "$tagged" != "$GITHUB_SHA" ]; then
    fail "The tag ${tag} points to the commit ${tagged}, but the push event is for the commit ${GITHUB_SHA}."
fi
if ! git merge-base --is-ancestor "$tagged" "$DEFAULT_REF"; then
    fail "The commit ${tagged} of the tag ${tag} is not on the default branch (${DEFAULT_REF})."
fi

if grep -q '^-----BEGIN PGP SIGNATURE-----' <<< "$object"; then
    fail "The tag ${tag} has an OpenPGP signature. Only SSH signatures are accepted."
fi
if awk '/^-----BEGIN / && $0 != "-----BEGIN SSH SIGNATURE-----" { found = 1 } END { exit !found }' <<< "$object"; then
    fail "The tag ${tag} has a signature block that is not an SSH signature. Only SSH signatures are accepted."
fi
if ! grep -q '^-----BEGIN SSH SIGNATURE-----' <<< "$object"; then
    fail "The tag ${tag} is not signed."
fi
if ! git -c gpg.format=ssh -c "gpg.ssh.allowedSignersFile=${signers}" verify-tag "$tag" > /dev/null 2>&1; then
    fail "The tag ${tag} is not signed with the key in ${key_file}."
fi
echo "The tag ${tag} is signed with the key in ${key_file}, is on the commit ${tagged} and is merged into ${DEFAULT_REF}."
