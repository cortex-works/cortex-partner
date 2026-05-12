# Beta Readiness Roadmap

Last updated: 2026-05-12

## 1. Current Alpha State

- `v0.1.0-alpha.3` is published as a GitHub pre-release.
- Dynamic tools remain read-only and compact by default.
- Dry-run write planning and disabled executor boundary proofs are available through CLI and MCP surfaces, with diff previews, fixture-only apply and rollback proofs, fixture-only approval issuance, persistent preview or fixture audit ledger coverage, fixture-only recovery packets, and read-only MCP safety metadata, but real repository mutation remains disabled.
- Snapshot resources are available through local status/list/read flows.
- Dashboard planner and snapshot UI surfaces are implemented and proof-covered.
- MCP resource read/list/templates flows are implemented and validated.

## 2. Hard Limitations Before Beta

- Write tools remain disabled.
- Dashboard executor status remains disabled and repo mutation remains unavailable.
- No limited real executor opt-in UX review exists yet for staged approved repository mutation and recovery drill.
- Live providers remain env-gated and non-default.
- Token usage remains heuristic when provider telemetry is unavailable.
- Snapshot storage remains local SQLite only.
- Browser prune endpoint is still absent.
- Billing-accurate provider telemetry is not implemented.

## 3. Beta Exit Criteria

- A limited real executor opt-in UX with staged confirmations and recovery drill is approved before any write enablement work.
- Any future repository-mutation UX remains disabled until that opt-in design exists.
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
- Beta Batch F: limited real executor opt-in UX with staged confirmations and recovery drill.
- Beta Batch G: provider token telemetry architecture and storage design.
- Beta Batch H: live-provider dogfood stabilization and evidence cleanup.
- Beta Batch I: snapshot store maintenance UX, including prune/status ergonomics.

## 5. Explicit Non-Goals

- No unapproved write operations.
- No automatic provider calls.
- No tag movement.
- No release publish.