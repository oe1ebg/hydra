## 1. Workflow and check

- [x] 1.1 Rewrite `.github/workflows/pages.yml`: triggers, three jobs, concurrency, no official Pages action (H14.22, H14.23, H14.26).
- [x] 1.2 Rewrite `tools/check_pages_workflow.py` and its tests (H14.22, H14.23, H14.26, H14.27, H14.28, H14.32, H14.35).

## 2. Scripts

- [x] 2.1 `tools/pages_plan.py` and its tests (H14.27, H14.29, H14.32, H14.33).
- [x] 2.2 `tools/pages_publish.py`: unpack, check, publish, size limit, and its tests (H14.28, H14.30, H14.35).
- [x] 2.3 `tools/pages_index.py` and its tests (H14.31).
- [x] 2.4 `tools/pages_comment.py`, `tools/pages_api.py` and their tests with a fake of the API (H14.34).
- [x] 2.5 `tools/pages_missing.py` and its test (H14.33).
- [x] 2.6 Origin storage in `tools/check_web_build.py built`, and its tests (H14.36).

## 3. Wiring and text

- [x] 3.1 `tools/ci.sh` runs the new tests, and the recipe `pages-test` in the Justfile (H14.20).
- [x] 3.2 README section "Web app", `docs/RELEASING.md` and the scan for the Pages host (H14.24).
- [x] 3.3 `just spec-validate`
