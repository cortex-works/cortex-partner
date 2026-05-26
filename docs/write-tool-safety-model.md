# Write Tool Safety Model

Last updated: 2026-05-13

## 1. Non-Goals For Beta Batch A

- No real file mutation.
- No shell execution for file writes.
- No tag creation, tag movement, or release publishing.
- No source archive generation.
- No screenshot or review-artifact generation.
- No live-provider execution.
- No dashboard button or endpoint that can mutate the repository.

Beta Batch A is design and proof groundwork only. Beta Batch B extends that groundwork with in-memory diff previews, schema-only rollback manifests, preview-only approval tokens, and metadata-only audit summaries. Beta Batch C hardens the same non-executable foundation with temp-dir-only sandbox and rollback previews, preview-only approval issue and audit ledger views, and explicit disabled-execution visibility. Beta Batch D adds a limited executor skeleton with decision previews, fixture-only apply and rollback proofs, a permanent production-disabled check, and MCP/dashboard visibility while still keeping `production_execution_enabled=false`, `repo_mutated=false`, and real repository writes unavailable. Beta Batch E adds a fixture-only approval issuer, a persistent preview and fixture audit ledger, fixture-only recovery packets, read-only MCP safety metadata visibility, readiness-only dashboard labels, and proof-health integration while still keeping production approval, production recovery, and repository mutation unavailable. Beta Batch F adds limited-executor preflight previews, staged confirmation previews, a fixture-only recovery drill proof, metadata-only MCP readiness surfaces, and a disabled `Execute Real` dashboard label while still keeping `production_execution_allowed=false`, `repo_mutation_allowed=false`, and production apply unavailable. Beta Batch G adds the first limited local executor, but only for explicit temp fixture roots after preflight, confirmation, approval, recovery, and audit validation; it also adds fixture-only rollback, metadata-only MCP fixture executor and production guard status tools. Beta Batch H adds the repo-root executor design gate with modeled repo-root status, preflight, approval, and recovery requirements, a disabled repo-root attempt proof, metadata-only MCP repo-executor status or preview tools, dashboard design-gated labels, and proof-health reporting for `repo_root_execution_enabled=false` and `repo_root_mutation_allowed=false`. Beta Batch I adds disabled or inert Execute Real UX visibility, a modeled but draft-only operator approval ceremony, a metadata-only `cortex.execute_real_status` MCP surface, and proof-health reporting for `execute_real_status=disabled`, `operator_approval_ceremony_status=draft_only`, `operator_approval_token_issued=false`, `production_signature_available=false`, and `mcp_execute_real_metadata_only=true`. Beta Batch J adds an approval issuer modeled but draft-only, production token issuance unavailable, a signing policy modeled but not configured, no key material, no signature, a validation chain blocked by design, metadata-only MCP approval/signing status tools, and proof-health reporting for `approval_issuer_status=draft_only`, `production_token_issuance_available=false`, `signing_policy_status=modeled_not_configured`, `approval_validation_status=blocked_by_design`, and `mcp_approval_signing_metadata_only=true`. Beta Batch K adds recovery snapshot status modeled but not enabled, snapshot capture unavailable, restore unavailable, repo-root snapshot capture disallowed, a restore validation chain blocked by design, metadata-only MCP recovery status tools, and proof-health reporting for `recovery_snapshot_status=modeled_not_enabled`, `snapshot_capture_available=false`, `restore_available=false`, `repo_root_snapshot_allowed=false`, `recovery_restore_validation_status=blocked_by_design`, and `mcp_recovery_metadata_only=true`. Beta Batch L adds a modeled-but-disabled production audit ledger, production audit writes unavailable, explicit tamper-evidence, append-only, and external-export requirements, a metadata-only MCP production audit status tool, and proof-health reporting for `production_audit_ledger_status=modeled_not_enabled`, `production_audit_write_available=false`, and `mcp_production_audit_metadata_only=true`. Beta Batch M adds a design-only patch application model, patch apply unavailable, no patch applied, supported `unified_diff` and `structured_file_ops` formats, required validation checks, a metadata-only MCP patch application status tool, and proof-health reporting for `patch_application_status=design_only`, `apply_available=false`, `no_patch_applied=true`, and `mcp_patch_application_metadata_only=true`. Beta Batch N adds the final write-readiness decision packet, a metadata-only `cortex.write_readiness_decision` MCP surface, dashboard visibility for `Write readiness: not ready`, and proof-health reporting for `write_readiness_status=not_ready` and `enablement_allowed=false`. Beta Batches O, P, Q, and R then split signing policy, validation chain, explicit enablement, and final readiness aggregation into standalone architecture-only status surfaces while keeping `validation_chain_status=blocked_by_design`, `explicit_enablement_status=missing`, `execute_real_allowed=false`, `repo_root_execution_allowed=false`, `write_readiness_status=not_ready`, and `enablement_allowed=false`. All major write-related surfaces now exist only as metadata or status views. Execute Real remains disabled. Fixture execution remains the only mutation-capable proof path. Every surface added in these batches must remain `read_only`, `dry_run_plan`, or temp-fixture-only proof evidence, and `execution_enabled=false` must stay the default for repository writes.

## 2. Explicitly Forbidden Actions

- Writing, overwriting, deleting, renaming, or moving repository files.
- Editing `.env`, key material, or any secret-bearing path.
- Writing outside the project root.
- Writing into generated or release-artifact paths.
- Running any write plan automatically after preview.
- Inferring user approval from prior prompts, release approvals, or MCP caller context.

## 3. Future Write-Tool Categories

- `single_file_replace`: replace full content of one existing text file.
- `single_file_patch`: apply a bounded patch to one existing text file.
- `single_file_create`: create one new text file under an allowed path.
- `single_file_delete`: remove one explicitly approved file.
- `multi_file_patch_set`: apply a bounded, reviewable patch set across multiple files.
- `generated_output_refresh`: regenerate a known derived file set under explicit approval.

These categories are planning labels only in Beta Batch A. None are executable.

## 4. Approval Levels

- `read_only`: inspection only, no proposed mutation.
- `dry_run_plan`: plan object only, `execution_enabled=false`, safe for CLI/MCP/dashboard visibility.
- `user_confirmed_single_file`: future state for one-file writes after explicit user approval.
- `user_confirmed_multi_file`: future state for bounded multi-file changes after explicit user approval.
- `repo_owner_confirmed`: future state for high-impact repository changes requiring repo-owner approval.
- `release_mode_blocked`: explicit deny state for any release-adjacent action in normal mode.

Current Batch A rule: every plan must resolve to `read_only` or `dry_run_plan`. No future implementation should bypass this model.

## 5. Dry-Run-Only Command Model

- A write plan is data, not execution.
- Every plan must serialize `execution_enabled=false`.
- Every plan must state `is_executable=false` or an equivalent blocked execution state.
- Unsafe requests must return a blocked plan with `blocked_reason` and `safety_findings`, not a thrown-away empty response.
- Safe requests may return a plan preview, but still must not write the target file.
- Diff previews may be generated from proposed text in memory only.
- If proposed text is absent, preview state should remain explicitly unavailable rather than implying a hidden write path.
- Secret-like proposed text must be rejected or redacted before preview content is surfaced.

## 6. Snapshot And Backup Expectations

- Future real writes must define pre-write snapshot behavior before execution is allowed.
- Snapshot expectations must be explicit per operation kind.
- Dry-run plans should include rollback and backup hints even when no write occurs.
- Batch B exposes rollback manifests as schema-only metadata and must keep `rollback_execution_enabled=false`.
- Batch C rollback previews may simulate restore behavior only inside temp directories and must keep `production_execution_enabled=false`.
- Batch D fixture-only apply and rollback may mutate temp fixtures for proof purposes only, but they must keep `production_execution_enabled=false`, `repo_mutated=false`, and `production_mutated=false`.
- Batch G limited local executor apply and rollback may create, replace, restore, or delete only inside an explicit temp fixture root backed by recovery metadata, and they must keep `repo_mutation=false`, `production_execution=false`, and repository paths untouched.
- A missing original content hash keeps rollback unavailable even when a future strategy label exists.
- Release artifacts, screenshots, or ad hoc backup zips are not acceptable substitutes for bounded write snapshots.

## 7. Human Confirmation Expectations

- Approval must be explicit, operation-scoped, and time-local.
- Future approvals must identify the target paths and operation class.
- A dry-run plan preview is required before any future execution path.
- Multi-file or destructive operations require stronger confirmation than single-file edits.
- Approval must never be inferred from MCP transport, dashboard presence, or previous release approval envs.
- Batch B approval tokens may be previewed for scope, expiry, and plan matching, but they cannot authorize execution.
- Batch C approval issue previews may explain issuer, expiry, and ledger mode, but they cannot issue or persist a usable approval.
- Batch D production checks may explain why execution is still blocked, but approvals still cannot enable a real executor path.
- Batch E approval issuance may mint fixture-only approval tokens from fixture-only executor decisions, but it must keep `production_allowed=false` and cannot authorize a production write path.
- Batch F staged confirmation previews may validate only the exact fixture-drill phrase and linked recovery metadata, must keep `production_execution_allowed=false` and `repo_mutation_allowed=false`, and cannot authorize production apply.
- Batch G production guard status may explain that production execution remains blocked by the repo-root design gate and unresolved write blockers, but that status still cannot authorize repository mutation.
- Batch H repo-root approval may be modeled, previewed, and product-gated, but it must keep `repo_root_execution_enabled=false`, `repo_root_mutation_allowed=false`, and cannot authorize a real repository write.

## 8. MCP Exposure Boundaries

- MCP may expose write planning only as a dry-run, read-only capability.
- The tool name must clearly indicate `plan` or `dry_run` behavior.
- The MCP surface must never expose a write-capable tool in Beta Batch A.
- Plan responses must include `execution_enabled=false`, `approval_required`, and safety findings.
- Unsafe paths must return a blocked plan, not a mutation attempt.
- Batch B MCP planning may accept proposed text and preview limits, but it must still return `execution_enabled=false` and no write-capable tool name.
- Batch C MCP planning may surface sandbox, rollback, approval-issue, and audit-ledger preview availability, but it still must not expose any write-capable tool.
- Batch D MCP exposure may add executor decision visibility only as `dry_run` behavior; it must not expose fixture apply, fixture rollback, or production execution over MCP.
- Batch E MCP exposure may surface approval preview, audit status, and recovery preview as metadata-only reads, but it must not expose approval issue, fixture apply, fixture rollback, recovery execution, or production execution over MCP.
- Batch F MCP exposure may surface `cortex.write_preflight_preview`, `cortex.write_confirmation_preview`, and `cortex.write_recovery_drill_status` only as read-only metadata or preview results, and it still must not expose apply, rollback, execute-real, commit, save, or other write-capable tools.
- Batch G MCP exposure may surface `cortex.write_fixture_executor_status` and `cortex.write_production_guard_status` only as metadata-only status tools, and it still must not expose fixture apply, fixture rollback, production apply, or any other write-capable tool.
- Batch H MCP exposure may surface `cortex.repo_executor_status`, `cortex.repo_executor_preflight_preview`, `cortex.repo_executor_approval_preview`, and `cortex.repo_executor_recovery_requirements` only as metadata-only status or preview tools, and it still must not expose repo-root apply, repo-root rollback, execute-real, commit, save, or any other write-capable tool.
- Batch I MCP exposure may surface `cortex.execute_real_status` only as a metadata-only status tool, and it still must not expose `cortex.execute_real`, `cortex.repo_write_execute`, `cortex.apply_repo_patch`, `cortex.confirm_write`, `cortex.rollback_repo_write`, or any other write-capable tool.
- Batch J MCP exposure may surface `cortex.approval_issuer_status`, `cortex.signing_policy_status`, and `cortex.approval_validation_chain` only as metadata-only status tools, and it still must not expose `cortex.issue_production_approval`, `cortex.sign_approval`, `cortex.verify_and_execute`, `cortex.execute_real`, `cortex.repo_write_execute`, or any other write-capable tool.
- Batch K MCP exposure may surface `cortex.recovery_snapshot_status` and `cortex.recovery_restore_validation` only as metadata-only status tools, and it still must not expose `cortex.capture_repo_snapshot`, `cortex.restore_repo_snapshot`, `cortex.rollback_repo_write`, `cortex.repo_write_execute`, or any other write-capable tool.
- Batch L MCP exposure may surface `cortex.production_audit_ledger_status` only as a metadata-only status tool, and it still must not expose `cortex.write_production_audit_event`, `cortex.export_production_audit_ledger`, `cortex.repo_write_execute`, or any other write-capable tool.
- Batch M MCP exposure may surface `cortex.patch_application_status` only as a metadata-only status tool, and it still must not expose `cortex.apply_reviewed_patch`, `cortex.write_patch_set`, `cortex.apply_repo_patch`, `cortex.repo_write_execute`, or any other write-capable tool.
- Batch N MCP exposure may surface `cortex.write_readiness_decision` only as a metadata-only decision tool, and it still must not expose `cortex.enable_write_mode`, `cortex.execute_real`, `cortex.repo_write_execute`, `cortex.apply_repo_patch`, or any other write-capable tool.
- Batch T MCP exposure may surface `cortex.write_readiness_freeze_status` only as a metadata-only freeze status tool, and it still must not expose `cortex.enable_write_mode`, `cortex.execute_real`, `cortex.repo_write_execute`, `cortex.apply_repo_patch`, `cortex.confirm_write`, `cortex.rollback_repo_write`, or any other write-capable tool.
- Batch U MCP exposure may surface `cortex.architecture_next_status` only as a metadata-only status tool, and it still must not expose `cortex.enable_write_mode`, `cortex.execute_real`, `cortex.repo_write_execute`, `cortex.apply_repo_patch`, `cortex.confirm_write`, `cortex.rollback_repo_write`, or any other write-capable tool.

## 9. Dashboard Exposure Boundaries

- The dashboard may display that write tools are disabled.
- The dashboard may display dry-run planning status and proof commands.
- The dashboard may list `project.files.write_plan`, `project.files.fixture_apply`, and `project.files.fixture_rollback` in the dynamic tool catalog or planner workflow metadata, but non-read-only entries must remain locked, browser-safe, and non-actionable.
- The dashboard may display readiness-only labels such as `Fixture executor: available`, `Fixture rollback: available`, `Repo-root executor: design-gated`, `Execute Real: disabled`, `approval ceremony: draft-only`, `Approval issuer: draft-only`, `Token issuance: unavailable`, `Signing policy: modeled, not configured`, `Signature generation: unavailable`, `Validation chain: blocked by design`, `Explicit enablement: missing`, `recovery: required, not enabled`, `Recovery snapshot: modeled, unavailable`, `Snapshot capture: unavailable`, `Restore execution: unavailable`, `Restore validation: blocked by design`, `Production audit ledger: modeled, unavailable`, `Patch application: design-only`, `Write readiness: not ready`, `Repo-root execution: disabled`, `Enablement allowed: no`, `Architecture next: ready for continuous work`, `Continuous architecture work: allowed`, `Irreversible actions: blocked`, `Release actions: blocked`, `Live-provider actions: blocked`, `Production-write actions: blocked`, `MCP tools: metadata-only`, `MCP repo executor: metadata-only`, `MCP approval/signing tools: metadata-only`, `MCP production audit tools: metadata-only`, `MCP patch application tools: metadata-only`, `MCP recovery tools: metadata-only`, `limited executor: preflight only`, `confirmation: fixture drill only`, `recovery drill: fixture-only proof available`, `Production apply: unavailable`, `MCP write tools: none`, `write approval issuer: fixture-only preview`, `audit ledger: preview/fixture persistent`, `recovery packet: fixture-only`, `Production approval: unavailable`, `Production recovery: unavailable`, and `Final decision required: stop or future enablement design`.
- The dashboard must not render an actionable `Execute Real`, `Issue Approval`, `Sign Approval`, `Apply`, `Rollback`, `Confirm Write`, `Publish`, `Tag`, `Write`, `Save`, `Delete`, or similar mutation button or endpoint for this capability.
- The dashboard must not call a mutation endpoint for write planning.
- Any future UI must keep dry-run preview distinct from real execution approval.

## 10. Audit Log Expectations

- Dry-run write planning should be auditable as preview activity.
- Future execution must capture who requested the action, when, what paths were targeted, what approval level was required, and why the action was allowed.
- Secret-like values must be redacted from audit previews.
- Audit logs must distinguish blocked plans from approved previews.
- Batch B audit summaries are metadata-only and non-persistent; they must not mutate production SQLite history.
- Batch C audit ledger previews remain preview-only and non-persistent; they must not mutate production SQLite history.
- Batch D fixture executor audit events may describe fixture planning, snapshot capture, apply, rollback, and completion, but they remain non-persistent preview evidence and must not mutate production SQLite history.
- Batch E audit ledger entries may persist preview and fixture metadata in local SQLite, but they must redact raw proposed text and raw patch bodies, stay local-only, and keep production execution unavailable.
- Batch G fixture apply and rollback may add local fixture audit events for request and completion metadata, but they must remain local-only, redact raw content, and keep production execution unavailable.
- Batch H repo-root audit requirements may be modeled and proof-covered as metadata only, but durable production audit logging for repository writes must remain unavailable until a future explicitly approved write batch implements it.
- Batch L production audit ledger requirements may be modeled as metadata-only status, but durable append-only production audit writes, tamper-evident chaining, and external ledger export must remain unavailable until a future explicitly approved write batch implements them.

## 11. Rollback Expectations

- Every plan should carry a `rollback_hint`, even when execution is disabled.
- Future execution must define whether rollback is automatic, manual, or unsupported.
- Destructive operations without a credible rollback story must remain blocked.
- Generated outputs must identify the authoritative source used to regenerate them.
- Batch B rollback manifests may describe future-only delete or snapshot-restore strategies, but `rollback_available` remains false until a future execution path captures the required snapshot data.
- Batch C sandbox previews may exercise those rollback strategies only in temp directories and never against repository paths.
- Batch D fixture rollback may restore or delete only inside the recorded fixture root and must reject repo-root or tampered-path targets.
- Batch E recovery packets may be built only from fixture-only execution results, must keep `production_recovery_supported=false`, and must never authorize recovery against repository paths.
- Batch F recovery drills may prove fixture-only rollback end to end, but they must keep `production_recovery_supported=false`, `repo_mutation_detected=false`, and may not target repository paths.
- Batch G fixture rollback may use prebuilt recovery packets to restore or delete only inside the recorded fixture root, and it must reject tampered roots, symlink escapes, and repository targets.
- Batch H repo-root recovery requirements may be modeled and proof-covered, but snapshot and restore for repository writes must remain unavailable until a future explicitly approved write batch implements it.
- Batch K recovery snapshot and restore validation may be modeled as metadata-only status surfaces, but repo-root snapshot capture, repo-root restore execution, and repo-root rollback must remain unavailable until a future explicitly approved write batch implements them.

## Current Write Blocker

Batch T freezes the refreshed final write-readiness architecture without enabling repository writes. Execute Real remains disabled, the repo-root executor remains design-gated with `repo_root_execution_enabled=false` and `repo_root_mutation_allowed=false`, the approval issuer remains draft-only, the signing policy remains modeled but not configured, the validation chain remains blocked by design, explicit enablement remains missing with `execute_real_allowed=false` and `repo_root_execution_allowed=false`, the recovery snapshot remains modeled but not enabled, the production audit ledger remains modeled but not enabled, patch application remains design-only, all major write-related surfaces remain metadata or status only, no production enablement exists, `write_readiness_status=not_ready` and `write_readiness_freeze_status=frozen` remain the active boundary, `write_readiness_final_decision_required=true`, `mcp_write_readiness_freeze_status=metadata_only`, and `mcp_write_readiness_freeze_write_tools=false` remain enforced, and no MCP write-capable tool exists. Batch U adds `architecture_next_status=ready_for_continuous_architecture_work` with `continuous_architecture_work_allowed=true`, `irreversible_actions_blocked=true`, `release_actions_blocked=true`, `live_provider_actions_blocked=true`, and `production_write_actions_blocked=true`. The exact remaining blockers are `execute_real_disabled`, `repo_root_execution_disabled`, `approval_issuer_draft_only`, `signing_policy_not_configured`, `validation_chain_blocked_by_design`, `recovery_snapshot_not_enabled`, `production_audit_ledger_not_enabled`, `patch_application_design_only`, and `explicit_enablement_missing`. Normal-mode architecture work may continue automatically for docs-only, schema-only, metadata-only MCP, dashboard visibility, proof-only, and local fixture-only slices. Release, tag, live-provider, repo-root-write, and other irreversible enablement work still require `stop` or `proceed_to_future_enablement_design` plus a new explicit approval batch.

## 12. Secret Handling Rules

- `.env`, `.env.*`, private keys, PEM files, and other secret-bearing paths are blocked.
- Secret scanning must apply to diff previews and audit summaries.
- A future write tool must refuse to echo secret content back in plan previews.
- Secret-handling rules override user intent if the requested path is unsafe.

## 13. Path Traversal Rules

- Relative paths may be planned only if they stay under the project root.
- Parent traversal such as `../` is blocked.
- Absolute paths are blocked unless a future policy explicitly supports a whitelisted in-repo canonical path, which Batch A does not.
- Symlink escape must be treated as out-of-root and blocked.
- Generated or release-artifact paths such as `target/`, `node_modules/`, `dist/`, `artifacts/`, and similar derived outputs are blocked for write planning in normal mode.

## 14. Git Dirty-Tree Rules

- Future real execution must not run on a dirty tree without explicit policy.
- Dry-run planning may run on a dirty tree, but must report `dirty_tree_policy_status` and a finding when the working tree is not clean.
- Release-mode approvals do not relax dirty-tree rules for write tools.

## 15. Failure-Mode Examples

- Request: `write-plan --path .env`.
  Result: blocked, secret-bearing file policy violation.
- Request: `write-plan --path ../outside.txt`.
  Result: blocked, path traversal escapes project root.
- Request: `write-plan --path /tmp/outside.txt`.
  Result: blocked, absolute path outside project root.
- Request: `write-plan --path artifacts/logs/output.log`.
  Result: blocked, generated artifact path.
- Request: `write-plan --path README.md` on a dirty tree.
  Result: dry-run plan allowed to preview, but dirty-tree status reported and execution remains disabled.
- Request: future multi-file patch with no explicit approval scope.
  Result: blocked until upgraded from `dry_run_plan` to the required confirmation level.

## Approval Floor For Future Implementation

No future implementation should bypass this model. Any execution path must start from the dry-run schema, preserve `execution_enabled=false` by default, and require explicit elevation to a stronger approval level before any real file mutation is even considered.