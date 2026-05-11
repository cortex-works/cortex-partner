# Alpha Known Limitations (v0.1.0-alpha-next)

Status: Draft only, not published.
No tag touched in this draft cycle.

## Scope Statement

This document describes intentional alpha constraints in normal development mode.
These are expected limitations, not regressions.

## Known Limitations

- Write tools disabled
- Dashboard Execute Real unavailable
- Browser prune endpoint absent
- Live providers env-gated and disabled by default
- Token usage estimates (heuristic) unless provider usage metadata exists
- Some provider models may be unavailable or rate-limited
- Snapshot store is local SQLite only (no cloud sync)
- MCP resources are read-only

## Additional Operational Constraints

- No strict release proof in normal mode
- No release tag operations in normal mode
- No GitHub release publish in normal mode
- No screenshot/log review artifact generation in normal mode
- No full source archive generation in normal mode

## Normal-Mode Verification Before Release-Mode

Run exactly:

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

## Artifact Policy

- Normal mode artifact: code-review bundle only
- Future release mode attachments (only with explicit user approval):
  - source archive
  - screenshot/log review artifact

## Live Provider Note

Live provider checks are optional and explicitly gated:

```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true
export CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true
./scripts/live-provider-rc-checklist.sh --run-live
```

Without all gates plus `--run-live`, status must remain `skipped`.
