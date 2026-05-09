# Release Readiness Report

## Status

- Release readiness: RC-ready for local alpha packaging
- Release target: `v0.1.0-alpha.2`
- Release mode: Local Alpha
- Artifact integrity: ready
- UI review polish: ready
- Safe workflow dogfood: ready
- Live provider evidence: classified and env-gated by default
- `v0.1.0-alpha.1` remains on its original tag; alpha.2 is the refreshed packaging tag from current `HEAD`
- Rust verification: `563` tests passed
- Frontend verification: `100` tests passed
- Playwright verification: `32` tests passed
- Strict proof verification: `21` checks passed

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
- Safe partner workflow dogfood passes from current HEAD.
- Provider loop matrix proof passes from current HEAD.
- Strict proof regenerates the Phase 1.70 safe dogfood log bundle before packaging.

## Proof Summary

- Strict proof command: `CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh`
- Safe dogfood log command: `PHASE_NAME=phase1.70 ./scripts/generate-phase-dogfood-logs.sh`
- Clippy command inside strict proof:
  `cargo clippy --all-targets --all-features -- -D warnings`
- Screenshot regeneration command:
  `CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh`
- Review artifact command:
  `PHASE_NAME=phase1.70 ./scripts/package-review-artifacts.sh`
- Source archive command:
  `git archive --format=zip --output cortex-partner-v0.1.0-alpha.2-source.zip HEAD`

## Token Proof Summary

- `partner_workflow_proof: PARTIAL`
- `tool_backed_large_proof: PASS`

The partner-workflow benchmark currently reports orchestration overhead together with tool execution, so the release gate treats that result as explicit `PARTIAL` evidence rather than a hidden success.

Observed token benchmark numbers:

- partner workflow: `0%` input reduction, `47%` output reduction, `0%` total reduction on the measured `repo_summary_large --partner-workflow` scenario
- tool-backed large: remains above the release thresholds in proof runs, but the exact percentage varies with current repository context

Future token work remains provider-reported token accounting plus compact multi-step orchestration.

## Remaining Limitations

- Optional live provider evidence remains outside the safe proof path and is classified when enabled.
- Dashboard Execute Real remains unavailable.
- Dashboard dogfood status summaries are not yet surfaced in the browser UI.
- Dynamic write tools remain disabled.
- Browser real execution remains unavailable.

## Ship Decision

Ship for Local Alpha use after strict proof, fresh screenshots, fresh review
artifact, and clean source archive are all regenerated from the current HEAD.