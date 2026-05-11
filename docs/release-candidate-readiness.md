# Release Candidate Readiness

Status: Normal development mode, release-prep complete (no publish/no tags/no strict release proof)
Last updated: 2026-05-11

## Current Readiness

- Normal-mode product readiness: 97-98%
- Alpha release readiness: 93-95%

## Implemented in Scope

- Compact tools and compact result envelopes (summary-first, capped, secret-scanned)
- Snapshot store (local SQLite WAL) with read-only status/list/read flows
- MCP resources: read/list/templates, including safe resource link/readback
- Dashboard planner readiness panels and API-backed partner workflow surfaces
- Dashboard snapshot store cards and snapshot API endpoints
- Token estimate proofing (estimate-based unless provider usage exists)
- Code-review bundle policy (changed-files default, patch-only handling for large files)

## Verification Commands

Use these commands in normal mode.

```bash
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

## What Still Remains (Known Limitations)

- Write tools disabled
- Dashboard Execute Real unavailable
- Browser prune endpoint absent
- Token usage remains estimate-based when provider usage metadata is unavailable
- Release proof/tag/publish not run in normal mode

## Release-Mode Prerequisites

- Explicit user approval is required before any strict release proof, release artifact generation, tag operations, or publish actions.
- Release-mode approval envs must be explicit: `CORTEX_RELEASE_MODE_APPROVED=true`, `CORTEX_STRICT_PROOF_APPROVED=true`, `CORTEX_RELEASE_ARTIFACTS_APPROVED=true`, `CORTEX_TAG_APPROVED=true`, and `CORTEX_PUBLISH_APPROVED=true`.
- `./scripts/release-mode-approval-check.sh` is validation only; it must not run strict proof, generate artifacts, tag, publish, or call providers.
- Until that approval, remain in normal development mode.

## Artifact Rule in Normal Mode

- Normal-mode deliverable is code-review bundle only.
- Do not generate full source archive, screenshot/log review artifact, or strict release artifact in normal mode.

## Decision Point

Current state is prepared for publish decision only:

- See `docs/publish-decision-packet.md` for the explicit no-publish state, required approvals, and approve/do-not-publish paths.

- Approve publish
- Do not publish

No publish actions were performed in this readiness state.
