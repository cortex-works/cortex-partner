# Phase 1.67 Artifact Correction

Phase 1.67 is a proof-package correction pass, not a feature sprint.

The goal is to regenerate release evidence from the current repository HEAD so the uploaded review bundle matches the implemented Phase 1.66 runtime work.

## Required Outputs

- Fresh UI screenshots and `artifacts/ui-overview/screenshot-manifest.json`
- Safe dogfood logs under `artifacts/logs/phase1.67-*`
- Optional live dogfood logs only when real-provider gates are enabled
- Review artifact zip from `PHASE_NAME=phase1.67 ./scripts/package-review-artifacts.sh`
- Clean source archive from `git archive --format=zip --output cortex-partner-phase1.67-artifact-correction.zip HEAD`

## Acceptance

- The screenshot manifest `git_sha` matches `git rev-parse HEAD`
- The review artifact includes the fresh screenshots, manifest, this Phase 1.67 note, and the Phase 1.66 parity/model selection docs
- The review artifact includes phase-specific dogfood logs
- No secrets, `.env`, `node_modules`, `target`, or `dist` content are bundled

## Regeneration Commands

```bash
CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh
PHASE_NAME=phase1.67 ./scripts/package-review-artifacts.sh
git archive --format=zip --output cortex-partner-phase1.67-artifact-correction.zip HEAD
```