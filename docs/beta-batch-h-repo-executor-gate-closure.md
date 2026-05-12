# Beta Batch H Repo Executor Gate Closure

Last updated: 2026-05-13

## 1. Scope

- Normal mode only.
- No release, tag, publish, source archive, screenshot or log review artifact, or live-provider work.
- No repo-root writes, no production writes, no write-capable MCP tools, and no `Execute Real` enablement.
- Fixture execution remains the only mutation-capable proof path.

## 2. Delivered Surfaces

- `cortex-core::write_repo_executor` now defines the repo-root executor design gate with modeled repo-root status, preflight, approval, recovery requirements, and disabled attempt decisions.
- `cortex-cli` now exposes repo-root executor status, preflight, approval, recovery-requirements, and disabled-attempt preview commands without enabling repository mutation.
- Repo-root preflight is modeled and remains blocked by design, repo-root approval is modeled and product-gated, and repo-root recovery requirements are modeled while `repo_root_execution_enabled=false` and `repo_root_mutation_allowed=false` remain enforced.
- A disabled repo-root proof set now exists through `repo-executor-preflight-proof.sh`, `repo-executor-approval-proof.sh`, `repo-executor-recovery-plan-proof.sh`, and `repo-executor-disabled-proof.sh`.
- MCP now exposes `cortex.repo_executor_status`, `cortex.repo_executor_preflight_preview`, `cortex.repo_executor_approval_preview`, and `cortex.repo_executor_recovery_requirements` only as metadata-only repo-executor tools.
- The dashboard `Planner Proof Status` card now carries forward the Batch H design gate through `Repo-root executor: design-gated`, `Execute Real: disabled`, `approval ceremony: draft-only`, `MCP tools: metadata-only`, and `MCP repo executor: metadata-only` alongside the fixture executor and limited-executor readiness labels.
- `proof-health-summary.sh` now reports `repo_executor_design_status=ready`, `repo_executor_preflight_status=blocked_by_design`, `repo_executor_approval_status=modeled`, `repo_executor_recovery_status=required_not_enabled`, `repo_root_execution_enabled=false`, `repo_root_mutation_allowed=false`, `mcp_repo_executor_metadata_only=true`, `mcp_repo_executor_write_tools=false`, and `fixture_executor_status=pass`.
- Batch I extends this closure with disabled or inert Execute Real UX, a draft-only operator approval ceremony, a metadata-only MCP Execute Real status surface, and proof-health reporting for `execute_real_status=disabled`; see `docs/beta-batch-i-execute-real-ux-closure.md`.

## 3. Proof Outcomes

- `CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-preflight-proof.sh` -> passed
- `CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-approval-proof.sh` -> `7 passed, 0 failed, 0 warned`
- `CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-recovery-plan-proof.sh` -> `7 passed, 0 failed, 0 warned`
- `CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-disabled-proof.sh` -> `9 passed, 0 failed, 0 warned`
- `cargo test -p cortex-mcp repo_executor_boundary` -> `5 passed`
- `CORTEX_BIN=target/debug/cortex ./scripts/mcp-repo-executor-boundary-proof.sh` -> `12 passed, 0 failed, 0 warned`
- `cd apps/web && npm run test -- src/dashboard_ui.test.ts` -> `101 passed`
- `./scripts/proof-health-summary.sh --compact` -> `OVERALL: PASS`
- `./scripts/proof-health-summary.sh --json | python3 -m json.tool` -> passed
- `./scripts/proof-health-summary.sh --full --json | python3 -m json.tool` -> passed
- `./scripts/normal-proof-meta-audit.sh` -> passed

## 4. Guardrails Preserved

- `repo_executor_design_status=ready`
- `repo_executor_preflight_status=blocked_by_design`
- `repo_executor_approval_status=modeled`
- `repo_executor_recovery_status=required_not_enabled`
- `repo_root_execution_enabled=false`
- `repo_root_mutation_allowed=false`
- `production_execute_real_available=false`
- `execute_real_button_present=false`
- `mcp_repo_executor_metadata_only=true`
- `mcp_repo_executor_write_tools=false`
- `mcp_executable_write_tools=false`
- `production_write_executor_available=false`
- `repo_mutation_by_executor=false`
- `repo_mutation_by_limited_executor=false`
- `fixture_executor_status=pass`
- No repo-root write path was enabled, and fixture execution remains the only mutation-capable proof path.

## 5. Remaining Blockers

- Product-approved repo-root executor UX.
- Policy review for real repo-root writes.
- Approval issuer or signing for production.
- Recovery snapshot or restore implementation for repo-root writes.
- Durable audit ledger support for production writes.
- Secret-safe patch application review.
- Dirty-tree and rollback operator UX.
- Final explicit approval before any write enablement.

Batch I keeps those blockers intact while adding the extra Execute Real UX gate requirements: product approval for real Execute Real UX, no production approval token, no production signature, no execution path, metadata-only MCP Execute Real status, and no repo-root writes.