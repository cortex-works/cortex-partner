# Beta Readiness Roadmap

Last updated: 2026-05-14

## 1. Current Alpha State

- `v0.1.0-alpha.3` is published as a GitHub pre-release.
- Dynamic tools remain read-only and compact by default.
- Dry-run write planning, limited-executor preflight, staged confirmation, disabled executor boundary proofs, fixture-only apply and rollback proofs, fixture-only approval issuance, persistent preview or fixture audit ledger coverage, fixture-only recovery packets, fixture-only recovery drill proof, the repo-root executor design gate, the disabled Execute Real UX and draft-only approval ceremony, approval/signing readiness, recovery snapshot modeling, production audit ledger modeling, patch application modeling, and the final write-readiness decision packet are available through CLI, MCP, dashboard, and proof-health surfaces while real repository mutation remains disabled.
- Beta Batch T freezes the final write-readiness decision across CLI, MCP, dashboard, proof-health, and docs with metadata-only freeze surfaces and no write-capable MCP tools.
- Beta Batch U adds the architecture-next status across CLI, MCP, dashboard, proof-health, and docs so continuous normal-mode architecture work is allowed while irreversible, release, live-provider, and production-write actions remain blocked.
- Snapshot resources are available through local status/list/read flows.
- Dashboard planner and snapshot UI surfaces are implemented and proof-covered.
- MCP resource read/list/templates flows are implemented and validated.

## 2. Hard Limitations Before Beta

- Write tools remain disabled.
- Execute Real UX is visible only as disabled or inert status, production apply remains unavailable, and repo mutation remains unavailable.
- The repo-root executor is design-gated only; `repo_root_execution_enabled=false` and `repo_root_mutation_allowed=false` remain enforced.
- The operator approval ceremony is modeled but draft-only, no production approval token exists, no production signature exists, and no execution path exists.
- MCP write surfaces remain metadata-only, including limited-executor preflight, staged confirmation, recovery drill status, repo-root executor status or preview surfaces, `cortex.execute_real_status`, `cortex.write_readiness_decision`, and `cortex.write_readiness_freeze_status`.
- The final write-readiness packet reports `write_readiness_status=not_ready`, `enablement_allowed=false`, `explicit_enablement_status=missing`, `execute_real_allowed=false`, and `repo_root_execution_allowed=false`.
- The freeze layer reports `write_readiness_freeze_status=frozen`, `write_readiness_final_decision_required=true`, `write_readiness_stop_option_present=true`, `write_readiness_future_enablement_option_present=true`, `mcp_write_readiness_freeze_status=metadata_only`, `mcp_write_readiness_freeze_write_tools=false`, `execute_real_allowed=false`, and `repo_root_execution_allowed=false`.
- The architecture-next layer reports `architecture_next_status=ready_for_continuous_architecture_work`, `continuous_architecture_work_allowed=true`, `irreversible_actions_blocked=true`, `release_actions_blocked=true`, `live_provider_actions_blocked=true`, and `production_write_actions_blocked=true`.
- Exact modeled blockers remain `execute_real_disabled`, `repo_root_execution_disabled`, `approval_issuer_draft_only`, `signing_policy_not_configured`, `validation_chain_blocked_by_design`, `recovery_snapshot_not_enabled`, `production_audit_ledger_not_enabled`, `patch_application_design_only`, and `explicit_enablement_missing`.
- All major write-related models now exist only as metadata or status surfaces; no production enablement exists.
- Fixture execution remains the only mutation-capable proof path.
- Normal-mode architecture work may continue automatically for docs-only, schema-only, metadata-only MCP, dashboard visibility, proof-only, and local fixture-only work.
- Release, tag, live-provider, repo-root-write, and other irreversible enablement work still require an explicit approval batch.
- Live providers remain env-gated and non-default.
- Token usage remains heuristic when provider telemetry is unavailable.
- Snapshot storage remains local SQLite only.
- Browser prune endpoint is still absent.
- Billing-accurate provider telemetry is not implemented.

## 3. Beta Exit Criteria

- Product-approved future enablement-design work exists before any release, tag, live-provider, or repo-root write enablement discussion continues.
- Any future repository-mutation UX remains disabled until `repo_root_execution_enabled` and `repo_root_mutation_allowed` can remain policy-compliant.
- The exact modeled blockers from the write-readiness packet are resolved before any real repo-root write path is considered.
- Production approval issuer or signing, recovery snapshot or restore implementation, and durable audit ledger support are decided and documented before any real repo-root write path.
- Provider token telemetry architecture is decided and documented.
- The live-provider dogfood matrix is green or explicitly scoped out of beta.
- Release artifact scripts are stable and no longer need release-day repair work.
- Normal-mode proof runs are stable with no recurring flakes.

## 4. Recommended Next Batches

- Beta Batch A: completed; write-tool safety model, dry-run CLI/MCP planning, dashboard write-safety visibility, and proof-health integration landed with write tools still disabled.
- Beta Batch B: completed; bounded diff previews, rollback manifests, approval previews, audit summaries, MCP parity, and proof-health integration landed with write tools still disabled.
- Beta Batch C: completed; dry-run write planning was hardened into temp-dir sandbox and rollback previews, preview-only approval issue and audit ledger previews, MCP visibility flags, dashboard disabled-execution labels, and proof-health coverage while execution stayed disabled.
- Beta Batch D: completed; the disabled executor boundary is now proved through decision previews, fixture-only apply and rollback, a permanent production guard, MCP visibility, dashboard state labels, and proof-health coverage.
- Beta Batch E: completed; the safety layer now includes a fixture-only approval issuer, a persistent preview and fixture audit ledger, fixture-only recovery packets, read-only MCP safety metadata visibility, readiness-only dashboard labels, and proof-health coverage while production write execution remains unavailable.
- Beta Batch F: completed; limited-executor preflight, staged confirmation, fixture-only recovery drill, disabled `Execute Real` dashboard UX, metadata-only MCP status surfaces, and proof-health coverage are in place while production writes remain unavailable.
- Beta Batch G: completed; temp-fixture execution, rollback proof, production guard visibility, and metadata-only MCP status surfaces are in place without repository writes.
- Beta Batch H: completed; repo-root executor design-gate modeling, disabled proof coverage, metadata-only MCP repo-executor surfaces, dashboard design-gated status, and proof-health visibility are in place without repo-root writes.
- Beta Batch I: completed; Execute Real UX is visible only as disabled or inert status, the operator approval ceremony is modeled but draft-only, the MCP Execute Real surface is metadata-only, and proof-health tracks the disabled state without enabling repo-root writes.
- Beta Batch J: completed; approval issuer, signing policy, and validation-chain readiness are modeled only as status or metadata and remain blocked by design.
- Beta Batch K: completed; recovery snapshot and restore validation are modeled only as status or metadata and remain disabled.
- Beta Batch L: completed; production audit ledger readiness is modeled only as status or metadata and remains disabled.
- Beta Batch M: completed; patch application readiness is modeled only as status or metadata and remains design-only.
- Beta Batch N: completed; write readiness is now aggregated into the initial `not_ready` decision packet with `enablement_allowed=false` and exact modeled blockers.
- Beta Batch O: completed; signing policy readiness is now modeled as a standalone status surface and remains metadata-only.
- Beta Batch P: completed; the standalone validation chain remains metadata-only and blocked by design.
- Beta Batch Q: completed; explicit enablement remains a standalone missing state with `execute_real_allowed=false` and `repo_root_execution_allowed=false`.
- Beta Batch R: completed; final write readiness now aggregates the standalone signing-policy, validation-chain, and explicit-enablement architecture states while remaining `not_ready`.
- Beta Batch S: completed; the full normal-mode Rust matrix is green again without changing write boundaries.
- Beta Batch T: completed; the final write-readiness decision is now frozen across CLI, MCP, dashboard, docs, and proof-health with metadata-only freeze proofs and no write-capable MCP tools.
- Beta Batch U: completed; architecture-next metadata surfaces now expose continuous normal-mode architecture work in CLI, MCP, dashboard, proof-health, and docs while irreversible actions remain blocked. See `docs/beta-batch-u-architecture-next-closure.md`.
- Continue normal-mode architecture batches automatically for docs-only, schema-only, metadata-only MCP, dashboard visibility, proof-only, and local fixture-only work. Release, tag, live-provider, and production-write enablement remain approval-gated.

## 5. Explicit Non-Goals

- No unapproved write operations.
- No automatic provider calls.
- No tag movement.
- No release publish.