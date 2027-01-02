#!/usr/bin/env bash
# The cargo-deny step of tools/ci.sh. Usage: tools/deny_check.sh <pinned-version>
# Without cargo-deny the step is skipped with a note. With another version it warns and runs the check anyway.
# A failing check exits non-zero.
set -euo pipefail
pinned="${1:?usage: deny_check.sh <pinned-version>}"
if cargo deny --version >/dev/null 2>&1; then
  found="$(cargo deny --version | awk '{print $2}')"
  if [ "$found" != "$pinned" ]; then
    echo "   (warning: cargo-deny $found is installed, $pinned is pinned; running the check anyway)"
  fi
  cargo deny --locked check
else
  echo "   (skipped: cargo-deny not installed; the pinned version is $pinned)"
fi
