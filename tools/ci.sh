#!/usr/bin/env bash
# The checks of this repository: what `just ci` and a factory run execute. A step is skipped with a note while
# its input does not exist. CI never talks to a radio.
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n== %s\n' "$*"; }

# A factory run filters every diff itself and does not hand the list to the checks. A developer machine
# without the .local brief skips the step with a note; the pre-commit hook does not skip.
step "deny list"
if [ -n "${HYDRA_DENY_LIST:-}" ]; then python3 tools/check_deny_list.py
else echo "   (skipped: HYDRA_DENY_LIST not set)"; fi

step "no radio data"
python3 tools/check_no_radio_data.py --tracked

step "requirements (OpenSpec)"
if command -v npm >/dev/null; then just spec-validate
else echo "   (skipped: npm not installed)"; fi

step "conformance files"
# The generator makes the synthetic files again into a scratch directory. A tracked file that differs, a file
# without a MANIFEST entry and a MANIFEST entry without a file all show as a difference.
scratch="$(mktemp -d "${TMPDIR:-/tmp}/hydra-conformance.XXXXXX")"
trap 'rm -rf "$scratch"' EXIT
python3 -B conformance/generate.py "$scratch"
# The folder of the image-directory files has its own generator and its own comparison below.
diff -r -x generate.py -x __pycache__ -x directory -x frames -x stream "$scratch" conformance

step "conformance files (image directory)"
python3 -B conformance/directory/generate.py "$scratch/directory"
diff -r -x generate.py -x __pycache__ "$scratch/directory" conformance/directory

step "conformance files (frame transcripts)"
python3 -B conformance/frames/generate.py "$scratch/frames"
diff -r -x generate.py -x __pycache__ "$scratch/frames" conformance/frames

step "conformance files (packed streams)"
python3 -B conformance/stream/generate.py "$scratch/stream"
diff -r -x generate.py -x __pycache__ "$scratch/stream" conformance/stream

step "release workflow"
python3 -B tools/check_release_workflow.py
python3 -B tools/test_check_release_workflow.py

step "dist plan"
# The plan must have exactly the three archives hydra-<target>.tar.xz and the installer hydra-radio.rb. The release gate
# installs dist at the pinned version and runs the same check with the tag. No step regenerates the CI files.
if command -v dist >/dev/null; then dist plan --output-format=json | python3 -B tools/check_dist_plan.py
else echo "   (skipped: dist not installed)"; fi

step "dependencies and notices"
# One block for the dependency rules, the licence notices and the archive check. The cargo-deny version is pinned here:
# the release gate installs this version (tools/check_release_workflow.py compares the two). Without cargo-deny the
# deny check is skipped with a note. With another version it runs and warns. The notices check is never skipped.
DENY_VERSION="0.20.2"
python3 -B tools/test_notices.py
python3 -B tools/test_check_dist_plan.py
python3 -B tools/notices.py --output "$scratch/THIRD-PARTY-NOTICES.txt"
if ! cmp -s THIRD-PARTY-NOTICES.txt "$scratch/THIRD-PARTY-NOTICES.txt"; then
  diff -u THIRD-PARTY-NOTICES.txt "$scratch/THIRD-PARTY-NOTICES.txt" | head -n 20 || true
  echo "THIRD-PARTY-NOTICES.txt is out of date. Regenerate it with: just notices" >&2
  exit 1
fi
python3 -B tools/notices.py --covers THIRD-PARTY-NOTICES.txt
python3 -B tools/test_deny_check.py
bash tools/deny_check.sh "$DENY_VERSION"

step "browser target"
# The pack and the wasm crate of the page must build for the browser (capability product-web, H14.1).
if command -v rustup >/dev/null && rustup target list --installed 2>/dev/null | grep -qx wasm32-unknown-unknown; then
    cargo check -p hydra-pack --target wasm32-unknown-unknown --locked
    cargo check -p hydra-web-wasm --target wasm32-unknown-unknown --locked
else echo "   (skipped: the target wasm32-unknown-unknown is not installed)"; fi

step "pages workflow"
python3 -B tools/check_pages_workflow.py
python3 -B tools/test_check_pages_workflow.py
# The scripts of the Pages site: plan, index, publish, comment and finder. The tests use temporary repositories and a
# fake of the API, and need no network.
python3 -B tools/test_pages_plan.py
python3 -B tools/test_pages_publish.py
python3 -B tools/test_pages_comment.py

step "web checks (tests of the checks, pin of the kit packages)"
python3 -B tools/test_check_web_build.py
python3 -B tools/check_web_build.py pin

step "web page"
# The wasm package, the packages of the page, the type check, the page tests, the build and the checks of the built files.
node_major=0
if command -v node >/dev/null; then node_major="$(node -p 'process.versions.node.split(".")[0]')"; fi
if ! command -v pnpm >/dev/null; then echo "   (skipped: pnpm not installed)"
elif ! command -v wasm-pack >/dev/null; then echo "   (skipped: wasm-pack not installed)"
elif [ "$node_major" -lt 26 ]; then echo "   (skipped: Node 26 or newer needed, found $node_major)"
else
    pnpm --dir web/app run build:wasm
    pnpm --dir web/app install --frozen-lockfile
    pnpm --dir web/app run typecheck
    pnpm --dir web/app run test
    pnpm --dir web/app run build
    python3 -B tools/check_web_build.py binding
    python3 -B tools/check_web_build.py built
    # the built page holds the example: exactly one file of the output has the bytes of the conformance sample
    python3 -B - <<'PY'
import pathlib, sys
sample = pathlib.Path("conformance/directory/show_tables_basic.sample").read_bytes()
same = [p for p in pathlib.Path("web/app/dist").rglob("*") if p.is_file() and p.read_bytes() == sample]
if len(same) != 1:
    sys.exit(f"the built page must hold the example file once, found {len(same)}")
PY
fi

step "rust"
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked

printf '\nall steps done\n'
