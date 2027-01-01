## 1. Implementation

- [x] 1.1 `deny.toml` with the licence list, advisories, bans and sources (H1.6).
- [x] 1.2 `tools/ci.sh`: one block with the deny check, the notices check and the notices tests (H1.6, H1.7).
- [x] 1.3 Release gate: install the pinned cargo-deny and run `cargo deny check`. `tools/check_release_workflow.py` checks both. Tests: `test_gate_without_the_cargo_deny_step`, `test_cargo_deny_version_differs_from_the_pin` (H1.6).
- [x] 1.4 `tools/notices.py`, `tools/licenses/`, the Justfile recipe `notices` and the tracked file. Tests in `tools/test_notices.py` (H1.7).
- [x] 1.5 dist `include` and `tools/check_dist_plan.py`. Tests in `tools/test_check_dist_plan.py` (H1.7).
- [x] 1.6 Test: `test_committed_list_passes_and_a_missing_licence_fails` (H1.6).
- [x] 1.7 `docs/RELEASING.md` and `README.md` name the check and the notices file.
- [x] 1.8 `just spec-validate`
