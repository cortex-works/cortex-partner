# Publish Decision Packet (Archived After v0.1.0-alpha.3)

Status: Historical release-decision record. Do not treat this file as the current next-release approval packet.
Last updated: 2026-05-11

## Published Outcome

- GitHub pre-release published: `v0.1.0-alpha.3`
- Tagged commit SHA: `04362ba553f18f1e6b0c092476ba85b55c554a4c`
- Published assets:
  - `cortex-partner-v0.1.0-alpha.3-source.zip`
  - `cortex-partner-phase1.70-review-artifacts.zip`
  - `cortex-partner-code-review-04362ba.zip`
- `./scripts/verify-published-release.sh --json` returns `status=pass`

## What Changed Since This Packet Was Originally Written

- The annotated alpha tag was created.
- The GitHub pre-release was published.
- The expected assets were uploaded.
- The repository returned to normal development mode for post-release stabilization.

## Current Next-Step Docs

- `docs/beta-readiness-roadmap.md` tracks the beta blockers and next batches.
- `docs/alpha-known-limitations.md` tracks the active post-release limitation set.
- `docs/github-release-draft-v0.1.0-alpha-next.md` is the starting template for the next release cycle.

## Future Publish Rules

1. Approval to leave normal mode and enter release mode (`CORTEX_RELEASE_MODE_APPROVED=true`).
2. Approval to run strict release proof (`CORTEX_STRICT_PROOF_APPROVED=true`).
3. Approval to generate release artifacts (`CORTEX_RELEASE_ARTIFACTS_APPROVED=true`).
4. Approval to perform tag operations (`CORTEX_TAG_APPROVED=true`).
5. Approval to publish the GitHub release (`CORTEX_PUBLISH_APPROVED=true`).

Final sanity check command before any future release-mode action:

```bash
./scripts/release-mode-approval-check.sh --json | python3 -m json.tool
```

Expected result remains `status=blocked` until all five approval env vars are explicitly set.

## Future Release-Mode Artifact Policy

- Normal mode artifact: changed-files code-review zip only.
- Release mode artifacts: source archive and screenshot/log review artifact only after explicit approval.
- Use `docs/github-release-draft-v0.1.0-alpha-next.md` as the draft entry point for the next publish cycle.

## Post-Release Constraint

The alpha.3 publish is already complete. No new tag or publish action should be inferred from this archived packet.

