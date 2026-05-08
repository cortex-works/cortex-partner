# Phase 1.65 — Release UX Polish + Proof Gate Hardening

Phase 1.65 keeps scope on release polish only. No new product tracks were added.

## What Changed

- Screenshot-facing dashboard sections now render as reviewable cards instead of raw prototype rows.
- `scripts/final-release-proof.sh` now includes `cargo clippy --all-targets --all-features -- -D warnings` in the strict path and in the default proof path.
- `scripts/core-release-readiness.sh` no longer false-passes required checks. Required failures now fail the script; supplemental smokes warn instead of pretending to pass.
- `scripts/token-optimization-proof.sh` now separates `partner_workflow_proof` from `tool_backed_large_proof` and reports the actual partner-workflow limitation instead of masking it.
- `scripts/package-review-artifacts.sh` now packages the Phase 1.65 doc set by default alongside the manifest-backed screenshots.

## Proof Commands

```bash
# strict proof with clippy, browser acceptance, fresh screenshots, and fresh review artifact
CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh

# regenerate the 7 section-specific screenshots and manifest
CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh

# package the phase1.65 review artifact from the current manifest-backed screenshots
PHASE_NAME=phase1.65 ./scripts/package-review-artifacts.sh

# create the clean source archive from HEAD
git archive --format=zip --output cortex-partner-phase1.65-release-polish.zip HEAD
```

## Token Proof Status

- `partner_workflow_proof: PARTIAL`
- `tool_backed_large_proof: PASS`

The partner-workflow benchmark currently measures orchestration overhead together with tool execution. For this phase, that is documented and reported explicitly instead of being treated as a silent pass.

## Screenshot Manifest

`artifacts/ui-overview/screenshot-manifest.json` remains the source of truth for release screenshots.

Each entry records:

- timestamp (`generated_at`)
- current git SHA
- selector marker and screenshot path
- file size
- SHA-256 checksum

Packaging fails if screenshots are stale, missing, empty, duplicated, or checksum-mismatched.

## Remaining Limitations

- non-Ollama native loops pending
- dashboard Execute Real unavailable
- write tools disabled
- live provider parity env-gated

## Readiness

Release readiness remains **97%** for Local Alpha.