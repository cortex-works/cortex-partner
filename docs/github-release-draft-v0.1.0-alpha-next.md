# GitHub Release Draft Template: v0.1.0-alpha-next

Important: `v0.1.0-alpha.3` is already published. This file is only the starting template for the next release-notes cycle.
No future tag is assigned yet.

## Draft Intent

This file is a future release-notes draft only.
It is not a release execution artifact and does not describe the current published state.

## Highlights

- Compact read-only tool envelopes with bounded output
- Snapshot store with status/list/read access patterns
- MCP resources: read/list/templates with safe resource-read flow
- Dashboard planner readiness and snapshot status/recent views
- Code-review bundle policy for changed-files review flow
- Token optimization proofing with estimate-based accounting notes

## Known Limitations

- Write tools disabled
- Dashboard Execute Real unavailable
- Browser prune endpoint absent
- Live providers env-gated
- Token usage estimates (not billing-accurate)
- Some provider models may be unavailable/rate-limited
- Snapshot store local SQLite only
- MCP resources read-only

## Normal-Mode vs Release-Mode Artifact Policy

- Normal mode artifact: code-review bundle only
- Source archive: release mode only, explicit user approval required
- Screenshot/log review artifact: release mode only, explicit user approval required

## Normal-Mode Verification Commands (Before Any Release-Mode Decision)

```bash
./scripts/normal-proof-meta-audit.sh --self-test
./scripts/normal-proof-meta-audit.sh
./scripts/dashboard-planner-browser-proof.sh --self-test
./scripts/normal-verify-self-test.sh
./scripts/normal-verify.sh --fast --serial-rust
./scripts/normal-verify.sh --skip-web --rust-test-threads 1
CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh
./scripts/dashboard-planner-browser-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/dashboard-snapshot-api-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/mcp-ide-dogfood-proof.sh --json
CORTEX_BIN=target/debug/cortex ./scripts/compact-snapshot-store-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/token-optimization-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/partner-context-budget-proof.sh
./scripts/live-provider-rc-checklist.sh --json
cd apps/web && npm run typecheck
```

## Live Provider Validation (Optional, Never Default)

```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true
export CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true
./scripts/live-provider-rc-checklist.sh --run-live
```

Without all gates and `--run-live`, expected status is `skipped`.

## Publish Preconditions

For the archived alpha.3 publish record and the future approval rules, see `docs/publish-decision-packet.md`.

- Explicit user approval to enter release mode
- Explicit user approval for strict proof and release artifacts
- Explicit user approval for tag operations and publish actions
- Required approval envs: `CORTEX_RELEASE_MODE_APPROVED=true`, `CORTEX_STRICT_PROOF_APPROVED=true`, `CORTEX_RELEASE_ARTIFACTS_APPROVED=true`, `CORTEX_TAG_APPROVED=true`, `CORTEX_PUBLISH_APPROVED=true`
- `./scripts/release-mode-approval-check.sh` validates those approvals only and does not run strict proof, generate artifacts, tag, publish, or call providers.

Until a future release scope is approved, this file remains a template and no tag actions are permitted.
