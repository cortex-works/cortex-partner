# Phase 1.18 — Desktop Release Packaging Matrix

Status: deprecated/frozen as active direction after Phase 1.19 Web Dashboard Pivot.
This document is retained as historical reference only.
Existing desktop/Tauri code remains available for possible future reuse, but no additional desktop packaging work should be done in the active prototype scope.

Browser-first local dashboard work replaced this track because the backend already runs locally, a browser UI removes platform packaging burden, and the active prototype does not need installer/signing/notarization complexity.

## Summary

Phase 1.18 provides desktop release packaging matrix scaffolding without requiring packaging in default verification.

Completed in this phase:

- release matrix config for `macos-arm64`, `macos-x64`, `linux-x64`, `windows-x64`
- optional artifact manifest generator
- optional checksum helper
- improved desktop package smoke artifact reporting
- manual-only GitHub Actions release smoke workflow skeleton
- release notes template for operator use

Non-goals preserved:

- no mandatory package build in default CI checks
- no signing/notarization requirements by default
- no provider completions by default
- no CLI prompt execution by default

## Files Added

- `apps/desktop/release-matrix.json`
- `scripts/desktop-release-manifest.sh`
- `scripts/checksum-artifacts.sh`
- `.github/workflows/desktop-release-smoke.yml`
- `docs/release-notes-template.md`

## Files Updated

- `scripts/desktop-package-smoke.sh` (artifact reporting + optional checksums)

## Release Matrix Notes

Each platform entry is informational and includes:

- `enabled_by_default: false`
- target notes
- artifact patterns
- prerequisites
- smoke command
- expected outputs
- explicit `signing_required: false`
- explicit `notarization_required: false`

## Local Tooling Commands

Manifest generation (manual opt-in):

```bash
CORTEX_ENABLE_DESKTOP_RELEASE_MANIFEST=true \
CORTEX_DESKTOP_ARTIFACT_DIR=apps/desktop/src-tauri/target/release/bundle \
./scripts/desktop-release-manifest.sh
```

Checksum generation:

```bash
./scripts/checksum-artifacts.sh apps/desktop/src-tauri/target/release/bundle
cat SHA256SUMS
```

Desktop package smoke with optional checksum emission:

```bash
CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE=true \
CORTEX_DESKTOP_PACKAGE_BUILD=true \
CORTEX_DESKTOP_PACKAGE_CHECKSUMS=true \
./scripts/desktop-package-smoke.sh
```

## CI Workflow Skeleton

Workflow file: `.github/workflows/desktop-release-smoke.yml`

Current status: manual, experimental, and deprecated for active prototype work.

Properties:

- `workflow_dispatch` only (manual)
- OS matrix scaffold (Linux/macOS/Windows)
- package build step gated by workflow input
- optional artifact upload gated by workflow input
- no signing secrets required

## Validation Summary

Phase validation keeps existing defaults unchanged and local-only:

- `cargo test --all`
- desktop checks via `npm run check`
- smoke scripts remain skip-safe unless explicitly enabled
- no GitHub Actions in active prototype scope
- no paid CI/CD in active prototype scope
- minimal QA until post-alpha hardening prep

## Next Recommended Phase

Phase 1.19 — Web Dashboard Pivot.
