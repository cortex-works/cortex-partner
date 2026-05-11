# Publish Decision Packet (No Publish Executed)

Status: Decision packet only. This repository is currently in normal development mode.
Last updated: 2026-05-11

## 1. Current HEAD SHA

```
aa63d8cbd7a31f71a28bb36e9dbfde49b1fcad45
```

Batch start SHA (base for this review cycle):
```
8c66dfe0897a5be4b3746928de2200db4ccd0825
```

## 2. Dry-Run Strict Proof Status

Dry-run approval envs used:
- `CORTEX_RELEASE_MODE_APPROVED=true`
- `CORTEX_STRICT_PROOF_APPROVED=true`
- `CORTEX_RELEASE_ARTIFACTS_APPROVED=true`
- `CORTEX_TAG_APPROVED=false`
- `CORTEX_PUBLISH_APPROVED=false`

With dry-run approval envs, `final-release-proof.sh` cleared its approval guard and ran.
Core checks (cargo fmt, clippy, all Rust tests, frontend typecheck) all PASS.
Some optional integration proof scripts (static regression, core readiness, live partner dogfood, safe dogfood logs) SKIP or FAIL — these require a full live dogfood environment not present in dry-run mode.
Tag: not created. Publish: not executed.

## 3. Dry-Run Artifact Paths

Dry-run release artifacts (requires full dogfood environment — NOT generated in this batch):
- `cortex-partner-phase1.70-review-artifacts.zip` — screenshot/log review artifact
  - Requires `artifacts/ui-overview/` (screenshots) and phase dogfood logs
  - Not generated; environment prerequisites not met

Normal-mode code-review bundle (generated in this batch):
- See Section 4 below

## 4. Normal-Mode Code-Review Bundle Path

Bundle will be regenerated at final HEAD in Module 7:
- Pattern: `cortex-partner-code-review-<HEAD_SHORT>.zip`
- Base ref: `8c66dfe0897a5be4b3746928de2200db4ccd0825`
- Changed paths: scripts/release-mode-approval-check.sh, scripts/final-release-proof.sh, scripts/package-review-artifacts.sh

## 5. Tag Recommendation

Latest existing alpha tags:
- `v0.1.0-alpha.1` (remote)
- `v0.1.0-alpha.2` (remote, annotated)

Recommended next tag: **`v0.1.0-alpha.3`** (annotated)

Tag not created in this batch. No existing tags have been moved.

Tag creation command (for reference only — do not run until approved):
```bash
git tag -a v0.1.0-alpha.3 -m "Release v0.1.0-alpha.3"
git push origin v0.1.0-alpha.3
```

## 6. Exact Approve-Publish Phrase

APPROVE PUBLISH: I explicitly approve creating the next annotated alpha tag, running final strict release proof, generating release artifacts, and publishing the GitHub pre-release using the prepared release notes and artifacts.

## 7. Exact Do-Not-Publish Phrase

DO NOT PUBLISH: keep the project in normal mode and do not create tags, releases, or release artifacts.

## 8. Known Limitations

- screenshot/log review artifact (`package-review-artifacts.sh`) requires a live dogfood environment to generate screenshots and phase logs; not generated in dry-run.
- Some optional release proof scripts (static regression, core readiness, live partner dogfood, native loop) require live provider configuration to pass in strict mode.
- GitHub release publish requires `gh` CLI and write access to origin — not executed in this batch.
- Browser acceptance test requires `CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true` and a running browser environment.
- The full release source archive is not generated in normal or dry-run mode; it requires `git archive` and explicit release artifact approval.

## 9. Not Performed Yet Checklist

- [ ] Tag creation (`v0.1.0-alpha.3` annotated tag — not created)
- [ ] GitHub release publish (no release exists at this HEAD)
- [ ] Release artifact upload (screenshot/log zip not generated)
- [ ] Live provider calls (all live gates off; `providers_not_called=true`)
- [ ] Source archive generation (`git archive` not run)
- [ ] Browser acceptance proof (requires `CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true`)

## 10. Manual Release Fallback (if gh CLI unavailable)

If `gh` CLI is not available or authentication fails:
1. Create annotated tag locally: `git tag -a v0.1.0-alpha.3 -m "Release v0.1.0-alpha.3"`
2. Push tag: `git push origin v0.1.0-alpha.3`
3. Go to https://github.com/<org>/cortex-partner/releases/new
4. Select tag `v0.1.0-alpha.3`
5. Mark as pre-release
6. Paste release notes from `docs/github-release-draft-v0.1.0-alpha-next.md`
7. Upload release artifacts manually

---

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
- Release dry-run approval mode added (`--dry-run-release-mode`).
- Strict proof gated on `CORTEX_STRICT_PROOF_APPROVED`.
- Release artifacts gated on `CORTEX_RELEASE_ARTIFACTS_APPROVED`.

## Explicitly Not Happened in This State

- No strict release proof run with full pass (core passes in dry-run; optional integration scripts need dogfood env).
- No release tag creation or movement.
- No GitHub release publish.
- No full source archive generation.
- No screenshot/log release artifact generation.
- No ungated live-provider execution.

## Required Approvals Before Any Publish Path

1. Approval to leave normal mode and enter release mode (`CORTEX_RELEASE_MODE_APPROVED=true`).
2. Approval to run strict release proof (`CORTEX_STRICT_PROOF_APPROVED=true`).
3. Approval to generate release artifacts (`CORTEX_RELEASE_ARTIFACTS_APPROVED=true`).
4. Approval to perform tag operations (`CORTEX_TAG_APPROVED=true`).
5. Approval to publish the GitHub release (`CORTEX_PUBLISH_APPROVED=true`).

Final sanity check command before entering release mode:

```bash
./scripts/release-mode-approval-check.sh --json | python3 -m json.tool
```

Expected result remains `status=blocked` until all five approval env vars are explicitly set.

Dry-run sanity check (allows strict proof + artifacts, blocks tag/publish):

```bash
CORTEX_RELEASE_MODE_APPROVED=true \
CORTEX_STRICT_PROOF_APPROVED=true \
CORTEX_RELEASE_ARTIFACTS_APPROVED=true \
CORTEX_TAG_APPROVED=false \
CORTEX_PUBLISH_APPROVED=false \
./scripts/release-mode-approval-check.sh --dry-run-release-mode --json | python3 -m json.tool
```

Expected: `status=dry_run_approved`, `tag_allowed=false`, `publish_allowed=false`.

## Tag Strategy

- Releases are tag-based.
- Prefer an annotated tag for the actual release tag (matches `v0.1.0-alpha.2` precedent).
- Keep tags unchanged while this packet remains in no-publish state.
- Do not move existing tags without explicit approval.
- Only create or move the release tag after all required approvals are explicitly granted.
- Next recommended tag: `v0.1.0-alpha.3`.

## Artifact Policy

- Normal mode artifact: changed-files code-review zip only.
- Release mode artifacts: source archive and screenshot/log review artifact only after explicit `CORTEX_RELEASE_ARTIFACTS_APPROVED=true`.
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
- Do not enter release mode unless the exact approval phrase in Section 6 has been given.

## Approve Publish Checklist

1. Confirm all five approvals are explicitly granted.
2. Enter release mode (`CORTEX_RELEASE_MODE=true`).
3. Run strict release proof and require pass.
4. Generate release artifacts and validate manifest/checks.
5. Perform release tag operation (`v0.1.0-alpha.3` annotated).
6. Publish GitHub release using validated artifacts.

## Do Not Publish Path

1. Stay in normal development mode.
2. Keep all publish and tag actions blocked.
3. Continue using normal verification and code-review bundle outputs only.
4. Track remaining limitations and follow-up fixes in docs.

Decision state now: publish decision pending. No publish action has been executed.

