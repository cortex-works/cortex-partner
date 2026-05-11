# Release Hardening Topology

Last updated: 2026-05-11

## Timeline: alpha.2 To alpha.3

- `f80c927` marks the `v0.1.0-alpha.2` packaging baseline.
- `24f3538` to `62f9020` introduced the release approval gate, locked the release boundary, and added dry-run approval semantics.
- `9f8fa2d` and `aa63d8c` hardened strict-proof gating and validated dry-run artifact expectations.
- `5e12a53`, `d845528`, and `04362ba` finalized the publish decision flow, unblocked strict proof, and tightened release artifact secret scans at the tagged alpha.3 commit.
- `2e1bd4f` to `cc1cb2c` performed post-release stabilization: release notes on `main`, published-release verification, beta roadmap capture, proof-health rollup, doc reconciliation, and uploaded-zip audit.

## Release Gate Evolution

- Initial state: release execution was guarded procedurally and documented manually.
- Gate introduction: `release-mode-approval-check.sh` made the five approval envs explicit.
- Dry-run evolution: dry-run release mode separated strict proof and artifact validation from tag/publish permission.
- Archived release state: after alpha.3 publish, the publish-decision packet became a historical record rather than a live action plan.

## Live-Provider Safety Evolution

- `live-provider-rc-checklist.sh` became safe-by-default and reports `providers_not_called=true` unless all env gates are set and `--run-live` is explicitly passed.
- Post-release proof-health reporting now surfaces both `live_providers_called=false` and `live_providers_callable=false` in current normal mode.
- Live-provider work remains a bounded, opt-in diagnostic path rather than a default proof dependency.

## Artifact Packaging Evolution

- Code-review bundles became the default normal-mode deliverable.
- Large changed text files moved to patch-only handling when needed so review coverage remains complete without copying oversized files verbatim.
- Release artifacts stayed release-mode only: source archive and screenshot/log review artifact require explicit approval.
- Post-release uploaded zip auditing added a stable verification layer for the assets that were already published.

## Proof-Matrix Evolution

- `normal-proof-meta-audit.sh` added static proof-shape drift detection.
- `normal-verify.sh` added a serializable, timeout-bounded normal-mode proof harness.
- Dashboard, MCP, compact snapshot, token, and context-budget proofs expanded the non-release verification surface.
- `proof-health-summary.sh` now provides a reviewer-focused front door for the fast safety checks and the heavier normal-mode proof slice.

## Post-Release Stabilization Evolution

- The published release state is now re-checkable with `verify-published-release.sh` instead of ad hoc `git` and `gh` command chains.
- The active docs were rewritten to stop presenting alpha.3 as a pending publish.
- Beta blockers and batching order are recorded in dedicated planning docs instead of being rediscovered from release-prep artifacts.
- Uploaded release assets were verified and recorded in a checked-in audit document.

## Dependency Graph

```text
release approval gate
      ↓
strict proof
      ↓
artifact validation
      ↓
tag safety
      ↓
publish
      ↓
post-release verification
```

## Script Classes

### Normal-Mode Safe

- `./scripts/proof-health-summary.sh`
- `./scripts/verify-published-release.sh`
- `./scripts/normal-proof-meta-audit.sh`
- `./scripts/normal-verify.sh`
- `./scripts/package-code-review-bundle.sh`
- `./scripts/release-mode-approval-check.sh`
- `./scripts/live-provider-rc-checklist.sh` without `--run-live`

### Require Explicit Approval Envs

- `./scripts/final-release-proof.sh` requires `CORTEX_STRICT_PROOF_APPROVED=true`
- `./scripts/package-review-artifacts.sh` requires `CORTEX_RELEASE_ARTIFACTS_APPROVED=true`
- `./scripts/release-mode-approval-check.sh` consumes the full approval env set to determine whether release-mode actions are authorized

### Publish-Capable

- No checked-in script in this repository directly publishes a GitHub release.
- Actual publish remains an explicit operator action after approval checks and release validation are complete.

### Read-Only Verifiers

- `./scripts/verify-published-release.sh`
- `./scripts/proof-health-summary.sh`
- `./scripts/release-mode-approval-check.sh`
- `./scripts/live-provider-rc-checklist.sh` in default mode
- `./scripts/normal-proof-meta-audit.sh`
