# Beta Batch C Sandbox Preview Closure

Last updated: 2026-05-12

## 1. Scope

- Normal mode only.
- No tag work, release publish, source archive generation, screenshot or log review artifacts, or live-provider calls.
- No write-tool enablement, no `Execute Real`, and no repository mutation.
- No production SQLite write-execution ledger.
- All execution simulations use temp directories or in-memory data only.

## 2. Delivered Surfaces

- Shared secret scanning is now centralized in `cortex-core` and reused by CLI dry-run write planning and MCP `cortex.write_plan_dry_run`.
- Dry-run path policy is hardened for missing parents, safe parent existence, and symlink-boundary visibility so unsafe plans are blocked before any later executor work can inherit them.
- `WritePlan` now carries sandbox eligibility, safe-path metadata, and safe retained proposed text only when the plan is eligible for temp-dir preview flows.
- `cortex tools write-sandbox-preview` now simulates apply behavior in a temp directory only and proves `sandbox_execution_enabled=false` and `production_execution_enabled=false`.
- `cortex tools write-rollback-preview` now simulates rollback behavior in a temp directory only and proves `rollback_execution_enabled=false` and `production_execution_enabled=false`.
- `cortex tools write-approval-issue-preview` now previews issuer, expiry, scope, and preview-only ledger mode without issuing or persisting a usable approval.
- `cortex tools write-audit-ledger-preview` now emits deterministic event hashes and `ledger_hash` without writing SQLite rows or files.
- MCP dry-run write planning now surfaces `sandbox_eligible`, `sandbox_execution_enabled=false`, `production_execution_enabled=false`, `approval_issue_preview_available=true`, `audit_ledger_preview_available=true`, and `rollback_preview_available=true`.
- The dashboard `Planner Proof Status` card introduced the disabled-execution visibility that Batch D later refined into `Executor status: disabled`, `Fixture apply proof: available`, `Fixture rollback proof: available`, `Production execution: unavailable`, `Repo mutation: unavailable`, `Approval: preview only`, `Audit ledger: preview only`, and `Next blocker: production executor not implemented`.
- Proof-health and meta-audit scripts now track the new preview proofs and preview availability signals.

## 3. Proof Outcomes

- `cargo test -p cortex-cli secret`
- `cargo test -p cortex-mcp secret`
- `cargo test -p cortex-cli path_policy`
- `cargo test -p cortex-cli sandbox`
- `cargo test -p cortex-cli rollback`
- `cargo test -p cortex-cli approval`
- `cargo test -p cortex-cli audit_ledger`
- `cargo test -p cortex-mcp write_plan`
- `cargo check --workspace`
- `CORTEX_BIN=target/debug/cortex ./scripts/write-sandbox-preview-proof.sh` -> `7 passed, 0 failed, 0 warned`
- `CORTEX_BIN=target/debug/cortex ./scripts/write-rollback-preview-proof.sh` -> `8 passed, 0 failed, 0 warned`
- `CORTEX_BIN=target/debug/cortex ./scripts/write-approval-issue-proof.sh` -> `8 passed, 0 failed, 0 warned`
- `CORTEX_BIN=target/debug/cortex ./scripts/write-audit-ledger-proof.sh` -> `7 passed, 0 failed, 0 warned`
- `CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-plan-proof.sh` -> `13 passed, 0 failed, 0 warned`
- `cd apps/web && npm run test -- src/dashboard_ui.test.ts` -> `101 passed`
- `cd apps/web && npm run typecheck`
- `./scripts/normal-proof-meta-audit.sh` -> `PASS`
- `./scripts/proof-health-summary.sh --json` -> `status=pass`
- `./scripts/proof-health-summary.sh --self-test` -> `24 passed, 0 failed`

## 4. Guardrails Preserved

- `write_tools_enabled=false`
- `execution_enabled=false`
- `sandbox_execution_enabled=false`
- `rollback_execution_enabled=false`
- `production_execution_enabled=false`
- No repository files are mutated by sandbox, rollback, approval, or audit preview flows.
- No production SQLite audit or execution history is mutated.
- MCP still exposes only `cortex.write_plan_dry_run` for write-adjacent planning.
- The dashboard remains read-only and still exposes no actionable write control.
- Secret-like preview content is blocked or redacted before preview surfaces are returned.

## 5. What Batch C Changed

- The dry-run write-planning system is now hardened enough to serve as the foundation for the disabled executor boundary that Batch D later proved.
- The root blocker is no longer missing planning schema or fixture-only executor proof. It is now the absence of a real executor opt-in design with approval, snapshot, rollback, audit persistence, dirty-tree guard, and user-visible recovery UX.
- Safe proposed text is retained only for safe plans so temp-dir previews can use plan JSON as transport without opening a real write path.
- Future enablement work can inherit one shared schema for diff previews, sandbox previews, rollback previews, approval previews, and audit previews while execution stays disabled.

## 6. Remaining Blockers Before Any Real Write Enablement

- Batch D has now closed the disabled executor boundary with fixture-only apply and rollback proofs, a permanent production-disabled check, MCP decision visibility, and dashboard state labels.
- No real executor opt-in design has been reviewed for approved repository mutation, persistent snapshot capture, rollback storage, durable audit persistence, dirty-tree enforcement, or recovery UX.
- No production snapshot capture or restore store exists for real writes.
- No persistent approval issuer, signer, or storage model exists.
- No production audit ledger persistence or replay model exists.
- Release-mode and live-provider paths remain intentionally outside write-execution scope.

## 7. Honest Next Step

The next write-related step is a real executor opt-in design with approval, snapshot, rollback, audit persistence, dirty-tree guard, and user-visible recovery UX. More dry-run planning schema work and disabled executor boundary proof are no longer the blocking problems.