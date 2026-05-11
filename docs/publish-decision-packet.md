# Publish Decision Packet (No Publish Executed)

Status: Decision packet only. This repository is currently in normal development mode.
Last updated: 2026-05-11

## Readiness Snapshot

- Normal-mode product readiness: 97-98%
- Alpha release readiness: 93-95%

## Complete in Normal Mode

- Normal-mode verification matrix completed for current RC cycle.
- Meta-audit and self-tests pass.
- Fast normal verify and targeted proofs pass.
- Dashboard/web typecheck passes.
- Live-provider checklist remains safe-by-default skip without explicit live gates plus `--run-live`.
- Code-review bundle path is available for review packaging.

## Explicitly Not Happened in This State

- No strict release proof run.
- No release tag creation or movement.
- No GitHub release publish.
- No full source archive generation.
- No screenshot/log release artifact generation.
- No ungated live-provider execution.

## Required Approvals Before Any Publish Path

1. Approval to leave normal mode and enter release mode.
2. Approval to run strict release proof.
3. Approval to generate release artifacts (source archive and screenshot/log review package).
4. Approval to perform tag operations.
5. Approval to publish the GitHub release.

Final sanity check command before entering release mode:

```bash
./scripts/release-mode-approval-check.sh --json | python3 -m json.tool
```

Expected result remains `status=blocked` until all five approval env vars are explicitly set.

## Tag Strategy

- Releases are tag-based.
- Prefer an annotated tag for the actual release tag.
- Keep tags unchanged while this packet remains in no-publish state.
- Do not move existing tags without explicit approval.
- Only create or move the release tag after all required approvals are explicitly granted.
- Tag action should happen after strict release proof and release artifact generation pass in release mode.

## Artifact Policy

- Normal mode artifact: changed-files code-review zip only.
- Release mode artifacts: source archive and screenshot/log review artifact only after explicit approval.
- Do not generate release-mode artifacts while this packet remains in no-publish state.

## Normal-Mode Verification Matrix

Run these commands before any release-mode decision:

```bash
./scripts/normal-proof-meta-audit.sh --self-test
./scripts/normal-proof-meta-audit.sh
./scripts/live-provider-rc-checklist.sh --self-test
./scripts/live-provider-rc-checklist.sh --json | python3 -m json.tool
./scripts/release-mode-approval-check.sh --self-test
./scripts/release-mode-approval-check.sh --json | python3 -m json.tool
./scripts/dashboard-planner-browser-proof.sh --self-test
./scripts/normal-verify-self-test.sh
./scripts/normal-verify.sh --fast --serial-rust
./scripts/normal-verify.sh --skip-web --rust-test-threads 1
CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh
./scripts/dashboard-planner-browser-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/dashboard-snapshot-api-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/mcp-ide-dogfood-proof.sh --json
CORTEX_BIN=target/debug/cortex ./scripts/compact-snapshot-store-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/token-optimization-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/partner-context-budget-proof.sh
cd apps/web && npm run typecheck
cd ../..
```

## Release-Mode Warning

- Release mode is a separate approval state, not a continuation of normal mode.
- Approved status from `./scripts/release-mode-approval-check.sh` is validation only and does not run strict release proof, create artifacts, tag, publish, or call providers.
- Do not enter release mode unless the explicit approval phrase below has been given.

## Approve Publish Checklist

1. Confirm all five approvals are explicitly granted.
2. Enter release mode (`CORTEX_RELEASE_MODE=true`).
3. Run strict release proof and require pass.
4. Generate release artifacts and validate manifest/checks.
5. Perform release tag operation.
6. Publish GitHub release using validated artifacts.

## Do Not Publish Path

1. Stay in normal development mode.
2. Keep all publish and tag actions blocked.
3. Continue using normal verification and code-review bundle outputs only.
4. Track remaining limitations and follow-up fixes in docs.

## Exact Approval Phrase

APPROVE RELEASE MODE: I explicitly approve setting CORTEX_RELEASE_MODE_APPROVED=true, CORTEX_STRICT_PROOF_APPROVED=true, CORTEX_RELEASE_ARTIFACTS_APPROVED=true, CORTEX_TAG_APPROVED=true, and CORTEX_PUBLISH_APPROVED=true, and I authorize proceeding with release-mode strict proof and release actions.

Decision state now: publish decision pending. No publish action has been executed.
