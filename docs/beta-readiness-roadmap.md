# Beta Readiness Roadmap

Last updated: 2026-05-13

## 1. Current Alpha State

- `v0.1.0-alpha.3` is published as a GitHub pre-release.
- Dynamic tools remain read-only and compact by default.
- Dry-run write planning, limited-executor preflight, staged confirmation, disabled executor boundary proofs, fixture-only apply and rollback proofs, fixture-only approval issuance, persistent preview or fixture audit ledger coverage, fixture-only recovery packets, fixture-only recovery drill proof, the Batch H repo-root executor design gate, and the Batch I disabled Execute Real UX plus draft-only operator approval ceremony are available through CLI, MCP, dashboard, and proof-health surfaces while real repository mutation remains disabled.
- Snapshot resources are available through local status/list/read flows.
- Dashboard planner and snapshot UI surfaces are implemented and proof-covered.
- MCP resource read/list/templates flows are implemented and validated.

## 2. Hard Limitations Before Beta

- Write tools remain disabled.
- Execute Real UX is visible only as disabled or inert status, production apply remains unavailable, and repo mutation remains unavailable.
- The repo-root executor is design-gated only; `repo_root_execution_enabled=false` and `repo_root_mutation_allowed=false` remain enforced.
- The operator approval ceremony is modeled but draft-only, no production approval token exists, no production signature exists, and no execution path exists.
- MCP write surfaces remain metadata-only, including limited-executor preflight, staged confirmation, recovery drill status, repo-root executor status or preview surfaces, and `cortex.execute_real_status`.
- Fixture execution remains the only mutation-capable proof path.
- Product approval for real Execute Real UX, policy review for real repo-root writes, production approval issuer or signing, recovery snapshot or restore implementation, durable production audit ledger support, dirty-tree and rollback operator UX, reviewed patch application approval, explicit enablement approval, and final explicit approval are all still required before any repository mutation work can be considered.
- Live providers remain env-gated and non-default.
- Token usage remains heuristic when provider telemetry is unavailable.
- Snapshot storage remains local SQLite only.
- Browser prune endpoint is still absent.
- Billing-accurate provider telemetry is not implemented.

## 3. Beta Exit Criteria

- Product-approved repo-root executor UX, policy review, and final explicit approval exist before any repo-root write enablement work.
- Any future repository-mutation UX remains disabled until `repo_root_execution_enabled` and `repo_root_mutation_allowed` can remain policy-compliant.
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
- Beta Batch J: provider token telemetry architecture and storage design.
- Beta Batch K: live-provider dogfood stabilization and evidence cleanup.
- Beta Batch L: snapshot store maintenance UX, including prune/status ergonomics.

## 5. Explicit Non-Goals

- No unapproved write operations.
- No automatic provider calls.
- No tag movement.
- No release publish.