# Beta Planning Packet

Last updated: 2026-05-14

## 1. Current Verified State

- Review-batch baseline SHA: `cc1cb2c74ce2b02f80b612ede7e64d067b2c3661`
- Batch-start branch state: clean tree on `main`, synced with `origin/main`
- `./scripts/proof-health-summary.sh --json` returns `status=pass`
- `./scripts/verify-published-release.sh --json` returns `status=pass`
- `./scripts/normal-proof-meta-audit.sh --self-test` passes
- `cd apps/web && npm run typecheck` passes
- Batch R final write-readiness architecture refresh is reflected in CLI, MCP, dashboard, proof-health, and closeout docs
- Batch U continuous-architecture status is reflected in CLI, MCP, dashboard, proof-health, and closeout docs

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
- MCP write surfaces remain metadata-only, including limited-executor preflight, staged confirmation, recovery drill status, repo-root executor status or preview surfaces, `cortex.execute_real_status`, and `cortex.write_readiness_decision`
- The final write-readiness packet reports `write_readiness_status=not_ready` and `enablement_allowed=false`
- All major write-related models now exist only as metadata or status surfaces; no production enablement exists
- Fixture execution remains the only mutation-capable proof path
- Live-provider execution remains env-gated and non-default
- Token accounting remains heuristic when provider telemetry is unavailable
- Snapshot storage remains local SQLite only
- Browser prune endpoint remains absent
- Billing-accurate provider telemetry remains unimplemented

## 5. Beta Milestone Candidates

1. Exact modeled blockers remain `execute_real_disabled`, `repo_root_execution_disabled`, `approval_issuer_draft_only`, `signing_policy_not_configured`, `validation_chain_blocked_by_design`, `recovery_snapshot_not_enabled`, `production_audit_ledger_not_enabled`, `patch_application_design_only`, and `explicit_enablement_missing`
2. No production enablement exists; all major write-related surfaces remain metadata or status only
3. Normal-mode architecture work may continue automatically for docs-only, schema-only, metadata-only MCP, dashboard visibility, proof-only, and local fixture-only slices while release, tag, live-provider, and production-write enablement remain approval-gated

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
10. Beta Batch J is closed: approval issuer, signing policy, and validation-chain readiness remain metadata-only and blocked by design without enabling repo-root writes. See `docs/beta-batch-j-approval-signing-closure.md`.
11. Beta Batch K is closed: recovery snapshot and restore validation remain modeled but disabled, metadata-only, and non-executable. See `docs/beta-batch-k-recovery-model-closure.md`.
12. Beta Batch L is closed: production audit ledger requirements remain modeled but disabled, metadata-only, and non-executable. See `docs/beta-batch-l-production-audit-closure.md`.
13. Beta Batch M is closed: patch application remains design-only, metadata-only, and non-executable. See `docs/beta-batch-m-patch-application-closure.md`.
14. Beta Batch N is closed: the initial write-readiness decision packet reports `write_readiness_status=not_ready`, `enablement_allowed=false`, and exact modeled blockers while later follow-on policy separates continuous normal-mode architecture work from still-gated enablement decisions. See `docs/write-readiness-decision-packet.md` and `docs/beta-batch-n-write-readiness-closure.md`.
15. Beta Batch O is closed: signing policy readiness is now modeled as a standalone metadata-only architecture surface without enabling signing or repo-root writes. See `docs/beta-batch-o-signing-policy-closure.md`.
16. Beta Batch P is closed: the standalone validation-chain architecture is now modeled, proof-covered, metadata-only, and blocked by design. See `docs/beta-batch-p-validation-chain-closure.md`.
17. Beta Batch Q is closed: explicit enablement is now modeled as a standalone missing state with `execute_real_allowed=false` and `repo_root_execution_allowed=false`. See `docs/beta-batch-q-explicit-enablement-closure.md`.
18. Beta Batch R is closed: final write readiness is refreshed to aggregate the standalone signing-policy, validation-chain, and explicit-enablement architecture states while remaining `not_ready` with `enablement_allowed=false`. See `docs/write-readiness-decision-packet.md` and `docs/beta-batch-r-write-readiness-architecture-closure.md`.
19. Beta Batch T is closed: the final write-readiness decision is frozen across CLI, MCP, dashboard, proof-health, and docs with metadata-only freeze surfaces and no write-capable MCP tools. See `docs/beta-batch-t-write-readiness-freeze-closure.md`.
20. Beta Batch U is closed: architecture-next metadata surfaces now expose continuous normal-mode architecture work in CLI, MCP, dashboard, proof-health, and docs while irreversible actions remain blocked. See `docs/beta-batch-u-architecture-next-closure.md`.
21. No production enablement batch is approved. Continue normal-mode architecture batches automatically for docs-only, schema-only, metadata-only MCP, dashboard visibility, proof-only, and local fixture-only work; release, tag, live-provider, and production-write enablement remain approval-gated.

## 8. Recommended Future Prompts

- Continue normal-mode architecture work automatically when the request is docs-only, schema-only, metadata-only MCP, dashboard visibility, proof-only, or local fixture-only.
- Require explicit human approval before release, tag, live-provider, repo-root-write, or other irreversible enablement work.
- If a request crosses that boundary, stop at `write_readiness_status=not_ready`, `write_readiness_freeze_status=frozen`, and `architecture_next_status=ready_for_continuous_architecture_work`.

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
- Write-capable execution is intentionally disabled; limited-executor preflight exists, continuous architecture work may proceed automatically within docs/schema/metadata-only MCP/dashboard/proof/local-fixture boundaries, but release/tag/live-provider/production-write enablement still requires one explicit user-approved batch.