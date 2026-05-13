# Beta Readiness Roadmap

Last updated: 2026-05-13

## 1. Current Alpha State

- `v0.1.0-alpha.3` is published as a GitHub pre-release.
- Dynamic tools remain read-only and compact by default.
- Dry-run write planning, limited-executor preflight, staged confirmation, disabled executor boundary proofs, fixture-only apply and rollback proofs, fixture-only approval issuance, persistent preview or fixture audit ledger coverage, fixture-only recovery packets, fixture-only recovery drill proof, the repo-root executor design gate, the disabled Execute Real UX and draft-only approval ceremony, approval/signing readiness, recovery snapshot modeling, production audit ledger modeling, patch application modeling, and the final write-readiness decision packet are available through CLI, MCP, dashboard, and proof-health surfaces while real repository mutation remains disabled.
- Snapshot resources are available through local status/list/read flows.
- Dashboard planner and snapshot UI surfaces are implemented and proof-covered.
- MCP resource read/list/templates flows are implemented and validated.

## 2. Hard Limitations Before Beta

- Write tools remain disabled.
- Execute Real UX is visible only as disabled or inert status, production apply remains unavailable, and repo mutation remains unavailable.
- The repo-root executor is design-gated only; `repo_root_execution_enabled=false` and `repo_root_mutation_allowed=false` remain enforced.
- The operator approval ceremony is modeled but draft-only, no production approval token exists, no production signature exists, and no execution path exists.
- MCP write surfaces remain metadata-only, including limited-executor preflight, staged confirmation, recovery drill status, repo-root executor status or preview surfaces, `cortex.execute_real_status`, and `cortex.write_readiness_decision`.
- The final write-readiness packet reports `write_readiness_status=not_ready`, `enablement_allowed=false`, `explicit_enablement_status=missing`, `execute_real_allowed=false`, and `repo_root_execution_allowed=false`.
- Exact modeled blockers remain `execute_real_disabled`, `repo_root_execution_disabled`, `approval_issuer_draft_only`, `signing_policy_not_configured`, `validation_chain_blocked_by_design`, `recovery_snapshot_not_enabled`, `production_audit_ledger_not_enabled`, `patch_application_design_only`, and `explicit_enablement_missing`.
- All major write-related models now exist only as metadata or status surfaces; no production enablement exists.
- Fixture execution remains the only mutation-capable proof path.
- The only next required human decision is to approve the next architecture batch or stop.
- Live providers remain env-gated and non-default.
- Token usage remains heuristic when provider telemetry is unavailable.
- Snapshot storage remains local SQLite only.
- Browser prune endpoint is still absent.
- Billing-accurate provider telemetry is not implemented.

## 3. Beta Exit Criteria

- Product-approved next architecture work exists before any repo-root write enablement discussion continues.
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
- No production enablement batch is scheduled. The only next human option is to approve the next architecture batch or stop.

## 5. Explicit Non-Goals

- No unapproved write operations.
- No automatic provider calls.
- No tag movement.
- No release publish.