# Beta Readiness Roadmap

Last updated: 2026-05-11

## 1. Current Alpha State

- `v0.1.0-alpha.3` is published as a GitHub pre-release.
- Dynamic tools remain read-only and compact by default.
- Dry-run write planning is available through CLI and MCP proof surfaces, with diff previews, rollback manifests, approval previews, and audit summaries, but real mutation remains disabled.
- Snapshot resources are available through local status/list/read flows.
- Dashboard planner and snapshot UI surfaces are implemented and proof-covered.
- MCP resource read/list/templates flows are implemented and validated.

## 2. Hard Limitations Before Beta

- Write tools remain disabled.
- Dashboard Execute Real remains unavailable.
- Live providers remain env-gated and non-default.
- Token usage remains heuristic when provider telemetry is unavailable.
- Snapshot storage remains local SQLite only.
- Browser prune endpoint is still absent.
- Billing-accurate provider telemetry is not implemented.

## 3. Beta Exit Criteria

- A safe write-tool design is approved before any enablement work.
- An Execute Real UX is designed behind explicit guards.
- Provider token telemetry architecture is decided and documented.
- The live-provider dogfood matrix is green or explicitly scoped out of beta.
- Release artifact scripts are stable and no longer need release-day repair work.
- Normal-mode proof runs are stable with no recurring flakes.

## 4. Recommended Next Batches

- Beta Batch A: completed; write-tool safety model, dry-run CLI/MCP planning, dashboard write-safety visibility, and proof-health integration landed with write tools still disabled.
- Beta Batch B: completed; bounded diff previews, rollback manifests, approval previews, audit summaries, MCP parity, and proof-health integration landed with write tools still disabled.
- Beta Batch C: Execute Real UX prototype behind a disabled flag.
- Beta Batch D: provider token telemetry architecture and storage design.
- Beta Batch E: live-provider dogfood stabilization and evidence cleanup.
- Beta Batch F: snapshot store maintenance UX, including prune/status ergonomics.

## 5. Explicit Non-Goals

- No unapproved write operations.
- No automatic provider calls.
- No tag movement.
- No release publish.