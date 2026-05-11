# Beta Planning Packet

Last updated: 2026-05-11

## 1. Current Verified State

- Review-batch baseline SHA: `cc1cb2c74ce2b02f80b612ede7e64d067b2c3661`
- Batch-start branch state: clean tree on `main`, synced with `origin/main`
- `./scripts/proof-health-summary.sh --json` returns `status=pass`
- `./scripts/verify-published-release.sh --json` returns `status=pass`
- `./scripts/normal-proof-meta-audit.sh --self-test` passes
- `cd apps/web && npm run typecheck` passes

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
- Diff previews, rollback manifests, approval previews, and audit summaries now share one non-executable schema across CLI and MCP
- `verify-published-release.sh` is the read-only source of truth for published alpha.3 state
- `proof-health-summary.sh` is the preferred summary front door for normal-mode health
- Changed-files review bundle packaging is the default review artifact path

## 4. Unsafe Or Unimplemented Areas

- Write tools remain disabled
- Dashboard `Execute Real` remains unavailable
- Live-provider execution remains env-gated and non-default
- Token accounting remains heuristic when provider telemetry is unavailable
- Snapshot storage remains local SQLite only
- Browser prune endpoint remains absent
- Billing-accurate provider telemetry remains unimplemented

## 5. Beta Milestone Candidates

1. Safe write-tool design review, still disabled by default
2. `Execute Real` UX design behind explicit guards
3. Provider telemetry architecture and storage design
4. Live-provider dogfood stabilization and evidence cleanup
5. Snapshot maintenance UX improvements for prune/status ergonomics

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
3. Follow with Beta Batch C to prototype the disabled `Execute Real` UX against this planning baseline, with no provider activation.
4. Use Beta Batch D to settle token telemetry architecture before expanding any operator-facing execution UX.
5. Defer Beta Batch E until the design surfaces above are stable; live-provider stabilization is expensive and environment-dependent.
6. Run Beta Batch F after the storage and telemetry boundaries are settled so prune/status UX can align with the final safety model.

## 8. Recommended Future Prompts

- Prompt for Batch C:
  - "Continue from the published alpha.3 post-release baseline and the beta planning packet. Normal mode only. Prototype the dashboard `Execute Real` UX behind a disabled flag with no provider calls and no change to the current read-only guarantees."
- Prompt for Batch D:
  - "Continue from the verified alpha.3 baseline. Normal mode only. Define provider token telemetry architecture and storage semantics so future billing-accurate accounting can replace the current heuristic estimates without weakening the compact-result safety model."

Archived closure note:
- Beta Batch A completed as a design-only, non-executable batch. Use `docs/beta-batch-a-write-safety-closure.md` as the closure record instead of reopening the original prompt.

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
- Write-capable execution is intentionally disabled and must remain so until a design-first batch explicitly changes that status.