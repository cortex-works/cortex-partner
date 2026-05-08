# Release Readiness Report

## Status

- Release readiness: **97%**
- Release mode: Local Alpha
- Artifact integrity: ready

## Verified Checks

- Rust workspace compiles cleanly.
- Rust tests pass.
- Frontend typecheck, tests, and build pass.
- Standalone Playwright `npm run e2e:v01` passes.
- Scripted browser acceptance passes.
- Strict release proof regenerates screenshots during the run.
- Screenshot manifest validates size, path, selector marker, and unique SHA-256.
- Review artifact packaging rejects excluded files and stale screenshot state.

## Proof Summary

- Strict proof command: `CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh`
- Screenshot regeneration command:
  `CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh`
- Review artifact command:
  `PHASE_NAME=phase1.64 ./scripts/package-review-artifacts.sh`

## Remaining Limitations

- Non-Ollama native loops are still pending.
- Dashboard Execute Real remains unavailable.
- Dynamic write tools remain disabled.
- Live provider parity remains env-gated and was not part of this release proof.

## Ship Decision

Ship for Local Alpha use after strict proof, fresh screenshots, fresh review
artifact, and clean source archive are all regenerated from the current HEAD.