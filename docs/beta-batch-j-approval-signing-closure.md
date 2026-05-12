# Beta Batch J Approval Signing Closure

Last updated: 2026-05-13

## 1. Scope

- Normal mode only.
- No release, tag, publish, source archive, screenshot or log review artifact, or live-provider work.
- No repo-root writes, no production writes, no write-capable MCP tools, no real Execute Real enablement, no production approval token issuance, and no real signature generation.
- Fixture execution remains the only mutation-capable proof path.

## 2. Delivered Surfaces

- `cortex-core::write_approval_issuer` now defines a production approval issuer state that is modeled but draft-only with `approval_issuer_status=draft_only`, `approval_issuer_available=false`, `production_token_issuance_available=false`, `no_token_issued=true`, and `no_write_performed=true`.
- `cortex-core::write_signing_policy` now defines a signing policy state that is modeled but not configured with `signing_policy_status=not_configured`, `signing_available=false`, `production_signature_available=false`, `private_key_material_configured=false`, `no_signature_created=true`, and `no_write_performed=true`.
- `cortex-core::write_approval_validation` now defines a validation chain blocked by design with `approval_validation_status=blocked_by_design`, `token_valid=false`, `signature_valid=false`, `production_execution_allowed=false`, and `no_write_performed=true`.
- `cortex-cli` now exposes `tools approval-issuer-status`, `tools signing-policy-status`, and `tools approval-validation-chain` only as read-only status or aggregation commands.
- MCP now exposes `cortex.approval_issuer_status`, `cortex.signing_policy_status`, and `cortex.approval_validation_chain` only as metadata-only status tools; it does not expose `cortex.issue_production_approval`, `cortex.sign_approval`, `cortex.verify_and_execute`, `cortex.execute_real`, `cortex.repo_write_execute`, or `cortex.apply_repo_patch`.
- The dashboard `Planner Proof Status` card now shows `Approval issuer: draft-only`, `Token issuance: unavailable`, `Signing policy: not configured`, `Signature generation: unavailable`, `Validation chain: blocked by design`, and `MCP approval/signing tools: metadata-only` without rendering actionable controls.
- `proof-health-summary.sh` now reports `approval_issuer_status=draft_only`, `approval_issuer_available=false`, `production_token_issuance_available=false`, `signing_policy_status=not_configured`, `signing_available=false`, `production_signature_available=false`, `approval_validation_status=blocked_by_design`, `mcp_approval_signing_metadata_only=true`, `mcp_approval_signing_write_tools=false`, `approval_issuer_status_proof=pass`, `signing_policy_status_proof=pass`, `approval_validation_chain_proof=pass`, and `mcp_approval_signing_boundary_proof=pass`.

## 3. Safety Invariants

- Approval issuer modeled but draft-only.
- Production token issuance unavailable.
- Signing policy modeled but not configured.
- No key material.
- No signature.
- Validation chain blocked by design.
- Execute Real remains disabled.
- MCP approval/signing surfaces are metadata-only.
- No repo-root writes are possible.

## 4. Proof Outcomes

- `CORTEX_BIN=target/debug/cortex ./scripts/approval-issuer-status-proof.sh` -> passed.
- `CORTEX_BIN=target/debug/cortex ./scripts/signing-policy-status-proof.sh` -> passed.
- `CORTEX_BIN=target/debug/cortex ./scripts/approval-validation-chain-proof.sh` -> passed.
- `CORTEX_BIN=target/debug/cortex ./scripts/mcp-approval-signing-boundary-proof.sh` -> passed.
- `./scripts/proof-health-summary.sh --self-test` -> passed.
- `./scripts/proof-health-summary.sh --compact` -> passed with the Batch J approval/signing fields present.
- `./scripts/normal-proof-meta-audit.sh` -> passed with the Batch J proof inventory present.

## 5. Remaining Blockers

- Product approval for real Execute Real UX.
- Policy review for real repo-root writes.
- Repo-root recovery implementation.
- Production audit ledger support.
- Reviewed patch application engine approval.
- Dirty-tree and rollback operator UX.
- Explicit enablement approval.
- Final explicit approval before any write enablement.