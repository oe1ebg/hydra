# Runbook for recurring tasks. `just` lists them.

set shell := ["bash", "-euo", "pipefail", "-c"]

default:
    @just --list

# The CLI is pinned in tools/openspec/package-lock.json and installed on first use, which needs the network once.
# Telemetry is off.
[doc("Run the pinned OpenSpec CLI: just spec list --specs, just spec show <item>")]
[positional-arguments]
spec *args:
    #!/usr/bin/env bash
    set -euo pipefail
    bin=tools/openspec/node_modules/.bin/openspec
    # npm writes its own copy of the lock file last, so this also catches a changed pin
    if [ ! tools/openspec/node_modules/.package-lock.json -nt tools/openspec/package-lock.json ]; then
        npm ci --prefix tools/openspec --ignore-scripts --no-audit --no-fund >&2
        touch tools/openspec/node_modules/.package-lock.json
    fi
    OPENSPEC_TELEMETRY=0 DO_NOT_TRACK=1 exec "$bin" "$@"

[doc("Run every check: what a factory run executes")]
ci:
    tools/ci.sh

[doc("Validate all specs, active changes and the archive (strict)")]
spec-validate:
    just spec validate --all --strict --no-interactive
    just spec validate --archived --no-interactive

[doc("Write THIRD-PARTY-NOTICES.txt again (run it when Cargo.lock changes)")]
notices:
    python3 -B tools/notices.py

[doc("Build the page of web/app into web/app/dist (needs pnpm, wasm-pack and Node 26 or newer)")]
web-build:
    pnpm --dir web/app run build:wasm
    pnpm --dir web/app install --frozen-lockfile
    pnpm --dir web/app run build

[doc("Run the tests of the Pages workflow check and of the Pages scripts")]
pages-test:
    python3 -B tools/check_pages_workflow.py
    python3 -B tools/test_check_pages_workflow.py
    python3 -B tools/test_pages_plan.py
    python3 -B tools/test_pages_publish.py
    python3 -B tools/test_pages_comment.py
    python3 -B tools/test_check_web_build.py
