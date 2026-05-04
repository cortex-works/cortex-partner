# Phase 1.17A - Desktop Packaging Live Build Validation

## Objective

Validate the desktop smoke and package smoke paths on a real developer machine with explicit env gates, while preserving skip-by-default safety in the normal verification flow.

## Validation Scope

- Keep default verification behavior unchanged (desktop/package smokes disabled unless explicitly enabled).
- Verify enabled desktop smoke path.
- Verify enabled desktop package smoke path without `tauri:build`.
- Verify optional full desktop package build path with `tauri:build`.
- Improve package smoke reporting for clearer CI/operator logs.

## Commands Executed

### Baseline (default-safe)

- `cargo fmt --all -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --all`
- `./scripts/cli-smoke.sh`
- `./scripts/mcp-smoke.sh`
- `./scripts/real-provider-smoke.sh` (expected SKIP unless explicitly enabled)
- `./scripts/cli-engine-smoke.sh` (expected SKIP unless explicitly enabled)
- `./scripts/desktop-smoke.sh` (expected SKIP unless explicitly enabled)
- `./scripts/desktop-package-smoke.sh` (expected SKIP unless explicitly enabled)
- `bash -n scripts/desktop-smoke.sh`
- `bash -n scripts/desktop-package-smoke.sh`

### Enabled Validation Paths

- `CORTEX_ENABLE_DESKTOP_SMOKE=true CORTEX_DESKTOP_SMOKE_INSTALL=true ./scripts/desktop-smoke.sh`
- `CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE=true CORTEX_DESKTOP_SMOKE_INSTALL=true ./scripts/desktop-package-smoke.sh`
- `CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE=true CORTEX_DESKTOP_SMOKE_INSTALL=true CORTEX_DESKTOP_PACKAGE_BUILD=true ./scripts/desktop-package-smoke.sh`

## Results

- Baseline verification passed with expected skip-by-default optional smokes.
- Enabled desktop smoke passed (`typecheck`, `build`, `tauri info`).
- Enabled desktop package smoke without build passed, with explicit package-build skip message.
- Optional full package build passed and produced:
  - `apps/desktop/src-tauri/target/release/cortex-desktop`

## Reporting Improvements (Module 5)

Updated `scripts/desktop-package-smoke.sh` to improve operator readability:

- Added mode summary output at start:
  - package smoke enabled/disabled
  - package build enabled/disabled
  - install permission flag
- Added per-step pass lines with elapsed seconds.
- Added total elapsed time summary.
- Added artifact path line when package build succeeds.
- Added explicit trap message with failure line for faster debugging.

## Safety and Policy Confirmation

- Default behavior remains non-invasive and skip-by-default for desktop/package smokes.
- Full package build remains opt-in via `CORTEX_DESKTOP_PACKAGE_BUILD=true`.
- No changes introduced to provider-execution defaults or setup wizard read-only guarantees.

## Phase Outcome

Phase 1.17A live validation goals are met on this machine, including successful optional end-to-end `tauri:build` execution under explicit env gates.