# Beta Batch M Patch Application Closure

## Scope

Beta Batch M closes the reviewed patch application design work for repo-root write readiness without enabling repository mutation. The delivered surfaces are status-only metadata for patch application readiness, MCP metadata-only exposure, dashboard visibility, and proof-health reporting.

## Delivered Surfaces

- `cortex-core/src/write_patch_application.rs` models `patch_application_status=design_only`, `apply_available=false`, and `no_patch_applied=true` while keeping patch application non-executable.
- The same patch application model records the supported future patch formats `unified_diff` and `structured_file_ops` plus the required checks `path_policy`, `secret_scan`, `binary_file_block`, `symlink_block`, `size_limit`, `line_count_limit`, `approval_validation`, `recovery_snapshot_available`, and `audit_ledger_available`.
- `cortex tools patch-application-status --json` exposes the new patch application status packet without applying patches, writing files, or mutating repo paths.
- MCP adds `cortex.patch_application_status` as a metadata-only tool. It still does not expose `cortex.apply_reviewed_patch`, `cortex.write_patch_set`, `cortex.apply_repo_patch`, or any other write-capable patch tool.
- The dashboard proof card, proof-health summary, and normal proof meta-audit now surface the Batch M patch application state alongside the earlier Execute Real, approval, signing, recovery, and production audit blockers.

## Safety Invariants

- Patch application remains design-only.
- Patch apply remains unavailable.
- No repo patch is applied.
- Required patch validation checks remain explicit.
- MCP patch application exposure remains metadata-only.
- No repo-root writes, patch application, or production mutation paths are enabled.

## Proof Outcomes

- `scripts/patch-application-status-proof.sh`
- `scripts/proof-health-summary.sh --self-test`
- `scripts/normal-proof-meta-audit.sh --self-test`

## Remaining Blockers

- Reviewed patch application implementation does not exist.
- Patch review approval for repo-root writes does not exist.
- Recovery snapshot support for repo-root patch application does not exist.
- Durable production audit ledger support for repo-root patch application does not exist.
- Explicit enablement approval does not exist.
- Final human approval before any write enablement does not exist.