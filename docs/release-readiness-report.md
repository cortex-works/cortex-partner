# Release Readiness Report

## Status

- Release readiness: **98%**
- Release mode: Local Alpha
- Artifact integrity: ready
- UI review polish: ready
- Safe workflow dogfood: ready
- Optional live provider evidence: env-gated by default, captured when gates are enabled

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
- Strict proof regenerates the Phase 1.69 safe dogfood log bundle before packaging.
- Native loop live proof is included in strict proof and phase log generation.

## Proof Summary

- Strict proof command: `CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh`
- Safe dogfood log command: `PHASE_NAME=phase1.69 ./scripts/generate-phase-dogfood-logs.sh`
- Clippy command inside strict proof:
  `cargo clippy --all-targets --all-features -- -D warnings`
- Screenshot regeneration command:
  `CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh`
- Review artifact command:
  `PHASE_NAME=phase1.69 ./scripts/package-review-artifacts.sh`
- Source archive command:
  `git archive --format=zip --output cortex-partner-phase1.69-live-provider-rc.zip HEAD`

## Token Proof Summary

- `partner_workflow_proof: PARTIAL`
- `tool_backed_large_proof: PASS`

The partner-workflow benchmark currently reports orchestration overhead together with tool execution, so the release gate treats that result as explicit `PARTIAL` evidence rather than a hidden success.

Observed token benchmark numbers:

- partner workflow: `0%` input reduction, `47%` output reduction, `0%` total reduction on the measured `repo_summary_large --partner-workflow` scenario
- tool-backed large: remains above the release thresholds in proof runs, but the exact percentage varies with current repository context

Future token work remains provider-reported token accounting plus compact multi-step orchestration.

## Remaining Limitations

- Optional live provider evidence remains env-gated by default and is only captured when explicit gates are enabled.
- Dashboard Execute Real remains unavailable.
- Dashboard dogfood status summaries are not yet surfaced in the browser UI.
- Dynamic write tools remain disabled.
- Browser real execution remains unavailable.

## Ship Decision

Ship for Local Alpha use after strict proof, fresh screenshots, fresh review
artifact, and clean source archive are all regenerated from the current HEAD.