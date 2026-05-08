# Phase 1.64 - Screenshot Integrity Closure

## Goal

Phase 1.64 closes the last release-artifact integrity gap for the Local Alpha
release flow.

The key rule is simple: strict proof must regenerate screenshots during the
current run, verify them with a manifest, and package a fresh review artifact
from those newly generated files.

## What Changed

- `scripts/ui-screenshot-overview.sh` now starts a local dashboard with a fresh
  `CORTEX_DATA_DIR`, waits for HTTP 200, and runs a dedicated Playwright
  programmatic capture helper.
- `apps/web/e2e/screenshot-overview.ts` captures section-specific screenshots by
  stable selector instead of repeated hash-navigation viewport screenshots.
- Screenshot output now includes `artifacts/ui-overview/screenshot-manifest.json`.
- The manifest records:
  - `generated_at`
  - `git_sha`
  - `dashboard_url`
  - `name`
  - `path`
  - `size_bytes`
  - `sha256`
  - `section_selector`
  - `marker_text`
- Screenshot generation fails if any screenshot is missing, empty, duplicate by
  checksum, or captured from a page containing secret markers or API-key-like
  text.
- `scripts/final-release-proof.sh` strict mode now regenerates screenshots and
  packages the review artifact during the same run.
- `scripts/package-review-artifacts.sh` now requires the manifest, validates
  checksum uniqueness, validates file sizes, and rejects stale or mismatched
  screenshot state.

## Commands

```bash
# Regenerate fresh screenshots + manifest
CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh

# Run strict proof with fresh screenshots and fresh review artifact packaging
CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh

# Package review artifact from the latest manifest-backed screenshots
PHASE_NAME=phase1.64 ./scripts/package-review-artifacts.sh

# Create clean source archive from HEAD
git archive --format=zip --output cortex-partner-phase1.64-screenshot-integrity.zip HEAD
```

## Artifact Set

- Source archive: `cortex-partner-phase1.64-screenshot-integrity.zip`
- Review artifact: `cortex-partner-phase1.64-review-artifacts.zip`
- Screenshot directory: `artifacts/ui-overview/`
- Manifest: `artifacts/ui-overview/screenshot-manifest.json`

## Browser Interaction Proof

The browser proof now validates real request traffic for dashboard controls:

- `POST /api/models/*/selected`
- `DELETE /api/models/*/selected`
- `POST /api/models/*/auto`
- `POST /api/tools/dynamic/*/enabled`
- `GET /api/partner/hybrid-plan`
- `GET /api/partner/token-report`
- `GET /api/partner/provider-parity`

The Playwright suite asserts request bodies for the POST endpoints and keeps the
dashboard safety checks in place:

- no `SECRET_SHOULD_NOT_APPEAR`
- no Execute Real browser affordance
- no API key leakage

## Remaining Limitations

- Non-Ollama native execution loops remain pending.
- Dashboard Execute Real remains unavailable.
- Write-capable tools remain disabled.
- Live provider parity remains env-gated.