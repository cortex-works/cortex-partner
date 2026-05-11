# Beta Batch B Write Planning Closure

Last updated: 2026-05-11

Status note: Beta Batch C is now complete. This document remains the historical closure note for the planning-only milestone; use `docs/beta-batch-c-sandbox-preview-closure.md` for the current temp-dir sandbox-preview baseline and the updated blocker list.

## 1. Scope

- Normal mode only.
- No release actions, tag changes, source archives, screenshot/log review artifacts, or live-provider calls.
- No write-tool enablement and no real file mutation.
- No filesystem mutation through the new planning or approval surfaces.

## 2. Delivered Surfaces

- `cortex-core` now generates bounded in-memory diff previews, stable content hashes, rollback manifests, approval previews, and metadata-only audit summaries from one shared dry-run write-plan schema.
- `cortex tools write-plan` now accepts proposed text, proposed file input, and preview-line limits while keeping `execution_enabled=false` and refusing unsafe or secret-like preview inputs.
- `cortex tools write-approval-preview` now evaluates approval scope, expiry, plan matching, and multi-file requirements without approving or executing anything.
- CLI write plans now carry `rollback_manifest`, `approval_request`, and `audit_summary` fields alongside diff preview metadata.
- MCP `cortex.write_plan_dry_run` now accepts `proposed_text` and `max_preview_lines` while exposing the same diff preview, rollback, approval, and audit fields through the shared schema.
- The dashboard `Planner Proof Status` card now shows diff preview readiness, rollback schema status, approval schema status, audit schema status, and the new proof commands while remaining read-only.
- `proof-health-summary.sh` now reports `write_execution_available=false`, `diff_preview_present=true`, `rollback_model_present=true`, `approval_model_present=true`, and `audit_model_present=true`.

## 3. Proof Outcomes

- `cargo test -p cortex-cli write_plan`
- `cargo test -p cortex-cli rollback`
- `cargo test -p cortex-cli approval`
- `cargo test -p cortex-cli audit`
- `cargo test -p cortex-mcp write_plan`
- `CORTEX_BIN=target/debug/cortex ./scripts/write-plan-dry-run-proof.sh` -> `19 passed, 0 failed, 0 warned`
- `CORTEX_BIN=target/debug/cortex ./scripts/write-approval-model-proof.sh` -> `11 passed, 0 failed, 0 warned`
- `CORTEX_BIN=target/debug/cortex ./scripts/write-plan-audit-proof.sh` -> `10 passed, 0 failed, 0 warned`
- `CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-plan-proof.sh` -> `13 passed, 0 failed, 0 warned`
- `cd apps/web && npm run test -- src/dashboard_ui.test.ts` -> `101 passed`
- `cd apps/web && npm run typecheck`
- `./scripts/proof-health-summary.sh --self-test` -> `19 passed, 0 failed`
- `./scripts/normal-proof-meta-audit.sh --self-test` -> `6 passed, 0 failed`

## 4. Guardrails Preserved

- `write_tools_enabled=false`
- `write_execution_available=false`
- `execution_enabled=false` in CLI, MCP, and approval-preview outputs
- `rollback_execution_enabled=false`
- Approval previews remain preview-only even when scope, expiry, and plan id match
- Audit summaries remain metadata-only and do not mutate production SQLite history
- Dashboard remains read-only and still does not render `Execute Real` or `Write Now`
- MCP still exposes only `cortex.write_plan_dry_run` for write-adjacent planning
- Proposed content is never written to the target path or stored as a production audit artifact

## 5. Remaining Blockers Before Real Write Enablement

- No real write executor exists.
- No disabled `Execute Real` UX has been implemented yet.
- No pre-write snapshot capture or restore store exists; rollback manifests are schema-only.
- No approval issuer, signer, or persistence model exists; approval previews are classification only.
- No persistent audit ledger exists for write execution; current audit summaries are testable JSON metadata only.
- No future write path has been reviewed for dirty-tree enforcement, snapshot capture, rollback execution, or secret-safe patch application.
- Live-provider and release-mode paths remain intentionally excluded from write planning.

## 6. Next Batch

Historical follow-through: Beta Batch C is now complete and hardened this planning baseline into temp-dir sandbox and rollback previews, preview-only approval issue and audit ledger previews, MCP visibility flags, dashboard disabled-execution labels, and proof-health coverage while keeping execution disabled.

Current blocker: the next write-related step is sandboxed execution proof and a separately reviewed limited executor design, not more dry-run planning schema work.
