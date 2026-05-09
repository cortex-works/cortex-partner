# Release Candidate Report

## Phase 1.68 Summary

- Release readiness: **98%**
- Strict safe proof: passing
- Safe provider dogfood: passing / skip-safe by default
- Safe partner workflow dogfood: passing
- Safe provider loop matrix: passing
- Optional live provider evidence: not run unless env gates are explicitly enabled

## Safe Dogfood Status

| Check | Status |
|---|---|
| `live-provider-dogfood.sh` | pass in safe mode; live provider calls skipped unless gated |
| `live-partner-workflow-dogfood.sh` | pass |
| `provider-loop-matrix-proof.sh` | pass |
| `partner_workflow_proof` | PARTIAL |
| `tool_backed_large_proof` | PASS |

## Live Gates

Optional live provider evidence requires all of the following:

- `CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true`
- `CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true`
- `CORTEX_ENABLE_REAL_PROVIDERS=true`
- `CORTEX_ENABLE_REAL_EXECUTION=true`

Without those gates, the release candidate remains safe, local-first, and quota-free.

## Remaining Limitations

- optional live provider evidence was not part of the safe release proof
- dashboard dogfood log visibility is deferred to a future UI enhancement
- browser real execution remains unavailable
- write tools remain disabled

## Manual RC Checklist

- run `PHASE_NAME=phase1.68 ./scripts/generate-phase-dogfood-logs.sh`
- run `PHASE_NAME=phase1.68 CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh`
- run `CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh`
- create `cortex-partner-phase1.68-live-workflow-dogfood.zip` from `HEAD`
- create `cortex-partner-phase1.68-review-artifacts.zip`
- confirm both archives exclude `.env`, key material, `target/`, `node_modules/`, `dist/`, and generated test junk