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

- Keep tags unchanged while this packet remains in no-publish state.
- Only create or move the release tag after all required approvals are explicitly granted.
- Tag action should happen after strict release proof and release artifact generation pass in release mode.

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

Decision state now: publish decision pending. No publish action has been executed.
