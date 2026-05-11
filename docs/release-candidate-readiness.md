# Release Candidate Readiness

Status: Archived post-release readiness snapshot. `v0.1.0-alpha.3` is already published and the repository is back in normal development mode.
Last updated: 2026-05-11

## Published Alpha Outcome

- GitHub pre-release published: `v0.1.0-alpha.3`
- Tagged commit SHA: `04362ba553f18f1e6b0c092476ba85b55c554a4c`
- Published assets verified: source zip, phase review artifact zip, and release code-review bundle
- `./scripts/verify-published-release.sh --json` returns `status=pass`

## What This File Means Now

- This file records the readiness surface that cleared the published alpha.3 release.
- It is no longer a no-publish gate or a pending release candidate checklist.
- Current beta planning lives in `docs/beta-readiness-roadmap.md`.
- Future release-note drafting starts from `docs/github-release-draft-v0.1.0-alpha-next.md`.

## Implemented In The Published Alpha

- Compact tools and compact result envelopes (summary-first, capped, secret-scanned)
- Snapshot store (local SQLite WAL) with read-only status/list/read flows
- MCP resources: read/list/templates, including safe resource link/readback
- Dashboard planner readiness panels and API-backed partner workflow surfaces
- Dashboard snapshot store cards and snapshot API endpoints
- Token estimate proofing (estimate-based unless provider usage exists)
- Code-review bundle policy (changed-files default, patch-only handling for large files)

## Verification Baseline

Use these commands to re-check the post-release normal-mode baseline.

```bash
./scripts/proof-health-summary.sh --json
./scripts/proof-health-summary.sh --full
./scripts/normal-proof-meta-audit.sh
./scripts/normal-verify.sh --fast --serial-rust
./scripts/normal-verify.sh --skip-web --rust-test-threads 1

CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/dashboard-snapshot-api-proof.sh
./scripts/dashboard-planner-browser-proof.sh

CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/mcp-ide-dogfood-proof.sh --json

CORTEX_BIN=target/debug/cortex ./scripts/compact-snapshot-store-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/token-optimization-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/partner-context-budget-proof.sh

cd apps/web && npm run typecheck
```

## Optional Live-Provider Validation (Explicitly Gated)

Do not run by default. Live checks require all gates and an explicit flag.

```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true
export CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true
./scripts/live-provider-rc-checklist.sh --run-live
```

Without all gates plus `--run-live`, checklist status must remain `skipped`.

## What Still Remains Before Beta

- Write tools disabled
- Dashboard Execute Real unavailable
- Browser prune endpoint absent
- Token usage remains estimate-based when provider usage metadata is unavailable
- Snapshot storage remains local SQLite only
- See `docs/beta-readiness-roadmap.md` for the tracked beta blockers

## Future Release-Mode Prerequisites

- Explicit user approval is required before any strict release proof, release artifact generation, tag operations, or publish actions.
- Release-mode approval envs must be explicit: `CORTEX_RELEASE_MODE_APPROVED=true`, `CORTEX_STRICT_PROOF_APPROVED=true`, `CORTEX_RELEASE_ARTIFACTS_APPROVED=true`, `CORTEX_TAG_APPROVED=true`, and `CORTEX_PUBLISH_APPROVED=true`.
- `./scripts/release-mode-approval-check.sh` is validation only; it must not run strict proof, generate artifacts, tag, publish, or call providers.
- Until that approval, remain in normal development mode.

## Artifact Rule in Normal Mode

- Normal-mode deliverable is code-review bundle only.
- Do not generate full source archive, screenshot/log review artifact, or strict release artifact in normal mode.

## Current Decision Point

The alpha.3 publish decision is closed. Current work is post-release stabilization and beta-roadmap closure:

- See `docs/publish-decision-packet.md` for the archived publish record and future approval rules.
- See `docs/beta-readiness-roadmap.md` for the next planned work.

- Continue normal-mode stabilization
- Prepare the next release only under explicit approval

No new publish actions should be performed from this archived readiness state.
