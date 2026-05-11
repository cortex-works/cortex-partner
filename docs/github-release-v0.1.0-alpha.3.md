# Cortex Partner v0.1.0-alpha.3 - Local Alpha

Pre-release: yes
Tag: `v0.1.0-alpha.3`
Tagged commit SHA: `04362ba553f18f1e6b0c092476ba85b55c554a4c`

## Headline

This alpha packages the current local-first release candidate for Cortex Partner with a passing strict release proof, clean release artifacts, and a read-only MCP/dashboard surface intended for review and controlled dogfooding.

## Proof Summary

- Strict release proof: 21 passed, 0 failed, 0 skipped.
- Normal proof matrix: all required commands passed.
- Normal proof highlights:
  - `normal-proof-meta-audit.sh --self-test`: 6 passed, 0 failed.
  - `normal-proof-meta-audit.sh`: 104 passed, 0 failed, 0 warned.
  - `dashboard-partner-api-proof.sh`: 64 passed, 0 failed, 0 warned.
  - `dashboard-planner-browser-proof.sh`: 3 passed, 0 failed, 0 warned.
  - `dashboard-snapshot-api-proof.sh`: 19 passed, 0 failed.
  - `mcp-resource-read-proof.sh`: 33 passed, 0 failed, 0 warned.
  - `mcp-ide-dogfood-proof.sh --json`: 28 passed, 0 failed.
  - `compact-snapshot-store-proof.sh`: 44 passed, 0 failed.
  - `token-optimization-proof.sh`: 22 passed, 0 failed, 0 warned.
  - `partner-context-budget-proof.sh`: 37 passed, 0 failed, 0 warned.
  - `normal-verify.sh --fast --serial-rust`: 9 steps passed.
  - `normal-verify.sh --skip-web --rust-test-threads 1`: 11 steps passed.

## Artifacts

- Source archive: `cortex-partner-v0.1.0-alpha.3-source.zip`
- Review artifact: `cortex-partner-phase1.70-review-artifacts.zip`
- Release execution code-review bundle: `cortex-partner-code-review-04362ba.zip`

All three zip artifacts passed `unzip -t` and excluded-file cleanliness checks.

## Highlights

- Compact read-only MCP tool envelopes and resource reads with bounded previews.
- Snapshot store status/list/read flows with compact persisted envelopes.
- Dashboard planner readiness flow and snapshot status/recent views remain green.
- Code-review bundle packaging supports release-start diff review with patch-only fallback for large files.
- Token optimization proofs continue to show large input reductions using compact tool results.

## Safety Constraints

- Live providers are env-gated and were not called by default during this release flow.
- Write tools remain disabled.
- Execute Real remains disabled.
- MCP resources remain read-only.
- Review flows stay bounded and secret-scanned.

## Known Limitations

- Token estimates are heuristic and not billing-accurate.
- Snapshot storage is local SQLite only.
- Some provider-specific live workflows remain env-gated and may be skipped when credentials or binaries are unavailable.
- Browser acceptance and dashboard review flows are validated locally; they are not a hosted production deployment.

## Install And Review

1. Download `cortex-partner-v0.1.0-alpha.3-source.zip` and unpack it locally.
2. Review `cortex-partner-phase1.70-review-artifacts.zip` for screenshots, manifests, and proof logs.
3. Review `cortex-partner-code-review-04362ba.zip` for the release-execution diff from `5e12a531bee2c2ab0c4b47c14cfe65b2107d0123` to the tagged commit.
4. Run `cargo test --all`.
5. Run `cd apps/web && npm run typecheck`.

## Pre-Release Note

This GitHub release must be marked as a pre-release. It is intended for local alpha evaluation and controlled review, not general availability.