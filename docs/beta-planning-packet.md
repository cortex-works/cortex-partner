# Beta Planning Packet

Last updated: 2026-05-13

## 1. Current Verified State

- Review-batch baseline SHA: `cc1cb2c74ce2b02f80b612ede7e64d067b2c3661`
- Batch-start branch state: clean tree on `main`, synced with `origin/main`
- `./scripts/proof-health-summary.sh --json` returns `status=pass`
- `./scripts/verify-published-release.sh --json` returns `status=pass`
- `./scripts/normal-proof-meta-audit.sh --self-test` passes
- `cd apps/web && npm run typecheck` passes
- Batch I disabled Execute Real UX closure is reflected in CLI, MCP, dashboard, and proof-health docs

## 2. Published Alpha State

- Published release: `v0.1.0-alpha.3`
- Tagged commit: `04362ba553f18f1e6b0c092476ba85b55c554a4c`
- Published assets were verified and audited
- The repository is back in normal development mode; alpha.3 is not a pending publish

## 3. Stable Infrastructure

- Release-mode approval boundary is explicit and documented
- Normal-mode proof harness and proof meta audit are stable
- Compact snapshot, dashboard, MCP, token, and context-budget proof scripts are stable normal-mode surfaces
- `docs/write-tool-safety-model.md` is the policy anchor for any future write-tool work
- Dry-run write planning is now proof-covered in both CLI and MCP while real mutation remains disabled
- Diff previews, temp-dir sandbox and rollback previews, approval previews, approval issue previews, audit summaries or ledger previews, disabled executor decision or fixture proofs, fixture-only approval issuance, persistent preview or fixture audit storage, fixture-only recovery packets, limited-executor preflight, staged confirmation, fixture-only recovery drill, and read-only MCP safety metadata now share one non-executable schema foundation across CLI and MCP
- `verify-published-release.sh` is the read-only source of truth for published alpha.3 state
- `proof-health-summary.sh` is the preferred summary front door for normal-mode health
- Changed-files review bundle packaging is the default review artifact path

## 4. Unsafe Or Unimplemented Areas

- Write tools remain disabled
- Execute Real UX is visible only as disabled or inert status, production apply remains unavailable, and repo mutation remains unavailable
- The repo-root executor is design-gated only; `repo_root_execution_enabled=false` and `repo_root_mutation_allowed=false` remain enforced
- The operator approval ceremony is modeled but draft-only, no production approval token exists, no production signature exists, and no execution path exists
- MCP write surfaces remain metadata-only, including limited-executor preflight, staged confirmation, recovery drill status, repo-root executor status or preview surfaces, and `cortex.execute_real_status`
- Fixture execution remains the only mutation-capable proof path
- Live-provider execution remains env-gated and non-default
- Token accounting remains heuristic when provider telemetry is unavailable
- Snapshot storage remains local SQLite only
- Browser prune endpoint remains absent
- Billing-accurate provider telemetry remains unimplemented

## 5. Beta Milestone Candidates

1. Product approval for real Execute Real UX before any repo-root write enablement
2. Policy review for real repo-root writes, including reviewed patch application approval
3. Production approval issuer or signing, durable production audit ledger support, explicit enablement approval, and final explicit approval before any write enablement
4. Recovery snapshot or restore implementation plus dirty-tree and rollback operator UX for repo-root writes
5. Provider telemetry architecture and storage design after the Execute Real UX design-only closure remains stable

## 6. Risk Ranking

High risk:
- write-tool design mistakes that would weaken the read-only safety boundary
- premature `Execute Real` exposure without explicit guardrails
- treating live-provider evidence as stable enough for default proof gating

Medium risk:
- token telemetry design drift between CLI, dashboard, and stored compact results
- release-day artifact maintenance regressions if future changes bypass the approval boundary
- snapshot maintenance UX changes that blur read-only versus destructive actions

Lower risk:
- reviewer-doc drift
- future release-note template drift
- re-auditing already settled alpha.3 publish facts instead of building on the verified packet

## 7. Suggested Batching Strategy

1. Beta Batch A is closed: the safety model, dry-run CLI/MCP planning surfaces, dashboard write-safety visibility, and proof-health integration are in place without enabling mutation. See `docs/beta-batch-a-write-safety-closure.md`.
2. Beta Batch B is closed: the write-planning system now includes bounded diff previews, rollback manifests, approval previews, audit summaries, MCP parity, dashboard visibility, and proof-health signals while execution stays disabled. See `docs/beta-batch-b-write-planning-closure.md`.
3. Beta Batch C is closed: the planning system is now hardened into a temp-dir sandbox preview foundation with preview-only approval issue and audit ledger coverage while execution stays disabled. See `docs/beta-batch-c-sandbox-preview-closure.md`.
4. Beta Batch D is closed: the disabled executor boundary is now proved through decision previews, fixture-only apply and rollback, a permanent production guard, MCP visibility, dashboard state labels, and proof-health coverage. See `docs/beta-batch-d-disabled-executor-closure.md`.
5. Beta Batch E is closed: the safety layer now includes a fixture-only approval issuer, a persistent preview and fixture audit ledger, fixture-only recovery packets, read-only MCP safety metadata visibility, readiness-only dashboard visibility, and proof-health coverage. See `docs/beta-batch-e-approval-audit-recovery-closure.md`.
6. Beta Batch F is closed: limited-executor preflight, staged confirmation, fixture-only recovery drill, disabled `Execute Real` dashboard UX, metadata-only MCP status surfaces, and proof-health coverage are in place without production writes. See `docs/beta-batch-f-limited-executor-preflight-closure.md`.
7. Beta Batch G is closed: the explicit temp-fixture executor, rollback proof, production guard visibility, and MCP boundary status surfaces are in place while repository writes remain unavailable. See `docs/beta-batch-g-fixture-executor-closure.md`.
8. Beta Batch H is closed: the repo-root executor design gate, modeled preflight or approval or recovery requirements, disabled repo-root proof set, metadata-only MCP repo-executor boundary, dashboard design-gated status, and proof-health coverage are in place without repo-root writes. See `docs/beta-batch-h-repo-executor-gate-closure.md`.
9. Beta Batch I is closed: Execute Real UX is visible only as disabled or inert status, the operator approval ceremony is modeled but draft-only, the MCP Execute Real surface is metadata-only, and proof-health tracks `execute_real_status=disabled` without enabling repo-root writes. See `docs/beta-batch-i-execute-real-ux-closure.md`.
10. Use Beta Batch J for provider telemetry architecture and storage design after the Execute Real UX closure remains stable and read-only.
11. Run Beta Batch K after the telemetry boundary is settled so live-provider stabilization can use the final safety model.
12. Run Beta Batch L after the storage and telemetry boundaries are settled so prune/status UX can align with the final safety model.

## 8. Recommended Future Prompts

- Prompt for Batch J:
  - "Continue from the verified alpha.3 baseline and the Execute Real UX closure. Normal mode only. Define provider token telemetry architecture and storage semantics so future billing-accurate accounting can replace the current heuristic estimates without weakening the compact-result safety model or the write-safety boundary."

Archived closure note:
- Beta Batch A completed as a design-only, non-executable batch. Use `docs/beta-batch-a-write-safety-closure.md` as the closure record instead of reopening the original prompt.
- Beta Batch C completed as a sandbox-preview hardening batch. Use `docs/beta-batch-c-sandbox-preview-closure.md` as the closure record instead of reopening the original prompt.
- Beta Batch D completed as a disabled-executor batch. Use `docs/beta-batch-d-disabled-executor-closure.md` as the closure record instead of reopening the original prompt.
- Beta Batch E completed as an approval, audit, recovery, and read-only visibility batch. Use `docs/beta-batch-e-approval-audit-recovery-closure.md` as the closure record instead of reopening the original prompt.
- Beta Batch F completed as a limited-executor preflight, confirmation, recovery-drill, and metadata-only visibility batch. Use `docs/beta-batch-f-limited-executor-preflight-closure.md` as the closure record instead of reopening the original prompt.
- Beta Batch G completed as the temp-fixture executor and rollback closure. Use `docs/beta-batch-g-fixture-executor-closure.md` as the closure record instead of reopening the original prompt.
- Beta Batch H completed as the repo-root executor gate closure. Use `docs/beta-batch-h-repo-executor-gate-closure.md` as the closure record instead of reopening the original prompt.
- Beta Batch I completed as the disabled Execute Real UX and draft-only operator approval ceremony closure. Use `docs/beta-batch-i-execute-real-ux-closure.md` as the closure record instead of reopening the original prompt.

## 9. What Should Not Be Re-Audited Again

- Do not re-discover whether `v0.1.0-alpha.3` is already published; use `verify-published-release.sh`.
- Do not re-derive the release approval env contract; use `release-mode-approval-check.sh` and the archived publish-decision packet.
- Do not re-inspect the uploaded alpha.3 zip files unless the published assets themselves change; use the checked-in artifact audit.
- Do not treat alpha.3 as an open publish candidate; that decision is closed.
- Do not remap the normal-mode proof surface from scratch when `proof-health-summary.sh` and `normal-proof-meta-audit.sh` are green.

## 10. Known Expensive Proof Paths

- `./scripts/final-release-proof.sh`
- `./scripts/package-review-artifacts.sh`
- `./scripts/generate-phase-dogfood-logs.sh`
- `./scripts/ui-screenshot-overview.sh`
- `./scripts/live-provider-rc-checklist.sh --run-live`
- `./scripts/live-provider-dogfood.sh`
- `./scripts/live-partner-workflow-dogfood.sh`
- `./scripts/dashboard-planner-browser-proof.sh` when full browser proof is intentionally requested

## Trust Without Rediscovery

- The published alpha.3 state is stable and already recorded in release docs and the release verifier.
- The normal-mode proof entrance is `proof-health-summary.sh`; treat its green state as the default baseline unless your change touches one of the underlying proof scripts.
- The uploaded alpha.3 assets were already audited and are not an open question.
- Live-provider paths are intentionally excluded from default proof flows.
- Write-capable execution is intentionally disabled; limited-executor preflight exists, but any future enablement still requires one explicit user-approved batch.