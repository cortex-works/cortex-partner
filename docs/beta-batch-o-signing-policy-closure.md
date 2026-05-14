# Beta Batch O Signing Policy Closure

## Scope

Beta Batch O closes the signing-policy architecture blocker without enabling production signing, reading key files, or exposing signature creation over CLI, MCP, the dashboard, or proof-health.

## Delivered Surfaces

- `cortex-core/src/write_signing_policy.rs` now models signing policy as `modeled_not_configured` with explicit requirements for signatures, key source configuration, operator identity, timestamps, and proof binding while keeping `signing_available=false`.
- `cortex tools signing-policy-status --json` exposes the signing policy architecture state without reading key files, loading secrets, creating signatures, or mutating repo paths.
- MCP keeps `cortex.signing_policy_status` metadata-only and now exposes the modeled-not-configured requirement flags without adding any of `cortex.sign`, `cortex.create_signature`, `cortex.approve_signature`, or `cortex.write_signature`.
- The dashboard proof card now shows `Signing policy: modeled, not configured` and lists the dedicated MCP signing boundary proof alongside the existing signing status proof.
- Proof health now reports `signing_policy_status=modeled_not_configured` and `signing_available=false`, and normal proof meta-audit inventories `scripts/mcp-signing-policy-boundary-proof.sh`.

## Safety Invariants

- `signing_policy_status` remains `modeled_not_configured`.
- `signing_available` remains `false`.
- `signature_required`, `key_source_required`, `operator_identity_required`, `timestamp_required`, and `proof_binding_required` all remain `true`.
- No key files are read.
- No signatures are created.
- No write-capable MCP signing tool exists.

## Proof Outcomes

- `scripts/signing-policy-status-proof.sh`
- `scripts/mcp-signing-policy-boundary-proof.sh`
- `scripts/mcp-approval-signing-boundary-proof.sh`
- `scripts/proof-health-summary.sh --self-test`
- `scripts/normal-proof-meta-audit.sh --self-test`
- `cd apps/web && npm run check`

## Remaining Blocker

- `signing_policy_not_configured`

## Current Gate

- Continue normal-mode architecture work automatically for docs-only, schema-only, metadata-only MCP, dashboard visibility, proof-only, and local fixture-only slices.
- Release, tag, live-provider, repo-root-write, and other irreversible enablement work still require `stop` or `proceed_to_future_enablement_design` behind a new explicit approval batch.