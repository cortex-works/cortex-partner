# Release Readiness Report

## Status

- Release readiness: **97%**
- Release mode: Local Alpha
- Artifact integrity: ready
- UI review polish: ready

## Verified Checks

- Rust workspace compiles cleanly.
- Rust tests pass.
- Clippy passes under strict release proof.
- Frontend typecheck, tests, and build pass.
- Standalone Playwright `npm run e2e:v01` passes.
- Scripted browser acceptance passes.
- Strict release proof regenerates screenshots and packages a fresh review artifact during the run.
- Screenshot manifest validates size, path, selector marker, and unique SHA-256.
- Review artifact packaging rejects excluded files and stale screenshot state.
- Core release readiness fails required checks instead of false-passing them.
- Token proof reports `partner_workflow_proof` and `tool_backed_large_proof` separately.

## Proof Summary

- Strict proof command: `CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh`
- Clippy command inside strict proof:
  `cargo clippy --all-targets --all-features -- -D warnings`
- Screenshot regeneration command:
  `CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh`
- Review artifact command:
  `PHASE_NAME=phase1.65 ./scripts/package-review-artifacts.sh`
- Source archive command:
  `git archive --format=zip --output cortex-partner-phase1.65-release-polish.zip HEAD`

## Token Proof Summary

- `partner_workflow_proof: PARTIAL`
- `tool_backed_large_proof: PASS`

The partner-workflow benchmark currently reports orchestration overhead together with tool execution, so the phase1.65 gate treats that result as explicit `PARTIAL` evidence rather than a hidden success.

## Remaining Limitations

- Non-Ollama native loops are still pending.
- Dashboard Execute Real remains unavailable.
- Dynamic write tools remain disabled.
- Live provider parity remains env-gated and was not part of this release proof.

## Ship Decision

Ship for Local Alpha use after strict proof, fresh screenshots, fresh review
artifact, and clean source archive are all regenerated from the current HEAD.