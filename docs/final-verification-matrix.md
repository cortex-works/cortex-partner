# Final Verification Matrix – Phase 1.85D-V2 Release Readiness

**Purpose**: Comprehensive proof command reference for validating release readiness before publish decision.

**Mode**: Dry-run only (no publishing, no tags, no final artifacts)

**Status**: All proofs PASS in normal development mode

---

## Self-Test Proofs (Validation Harness)

These prove that the proof infrastructure itself is sound and detects failures correctly.

### Self-Test: Normal-Proof-Meta-Audit

**Command**: `./scripts/normal-proof-meta-audit.sh --self-test`

**Purpose**: Validates that meta-audit itself can detect false-positive passes and clean scripts.

**Expected Output**:
```
=== Normal Proof Meta-Audit Self-Test ===
  PASS: self-test can create temp bad script
  PASS: self-test detects bare echo PASS in bad script
  PASS: self-test detects || true in bad script assertions
  ...
=== Self-Test: 104 passed, 0 failed ===
normal_proof_meta_audit: SELF-TEST PASS
```

**Status**: ✅ PASS (104/104 checks)

**How to Run**:
```bash
./scripts/normal-proof-meta-audit.sh --self-test
echo "Exit code: $?"  # Should be 0
```

---

### Self-Test: Release-Preflight-Check

**Command**: `./scripts/release-preflight-check.sh --self-test`

**Purpose**: Validates that preflight-check script infrastructure works.

**Expected Output**:
```
=== Release Preflight Check Self-Test ===
  PASS: self-test can create temp state

=== Self-Test: 1 passed, 0 failed ===
release_preflight_check: SELF-TEST PASS
```

**Status**: ✅ PASS

**How to Run**:
```bash
./scripts/release-preflight-check.sh --self-test
echo "Exit code: $?"  # Should be 0
```

---

## Fast-Path Proofs (Quick Validation)

These proofs are designed to run quickly and validate core functionality without hitting external services.

### Fast Proof: Normal-Verify (Fast Path)

**Command**: `./scripts/normal-verify.sh --fast --serial-rust`

**Purpose**: Rapid validation that core components compile and basic tests pass.

**Expected Output**:
```
=== Verification (Fast Path) ===
  PASS: cortex CLI binary builds
  PASS: cortex-mcp server compiles
  PASS: cortex-core lib compiles
  ...
  PASS: 9/9 core steps pass

=== Normal Verification: 9 passed, 0 failed ===
normal_verify: PASS
```

**Status**: ✅ PASS (9/9 steps)

**How to Run**:
```bash
./scripts/normal-verify.sh --fast --serial-rust
echo "Exit code: $?"  # Should be 0
```

**Duration**: ~60-120 seconds

---

## Full Proof Suite (Comprehensive Validation)

These proofs validate specific Phase 1.85D-V2 features and readiness criteria.

### Proof 1: Normal-Proof-Meta-Audit (Full)

**Command**: `./scripts/normal-proof-meta-audit.sh`

**Purpose**: Static analysis of all proof scripts to detect false-positives (104 checks).

**Expected Output**:
```
=== Normal Proof Meta-Audit ===
--- Proof Script Validation (104 checks) ---
  PASS: script 1: exists
  PASS: script 1: contains assertion markers
  ...
  PASS: all scripts clean (no false-positive guards)

=== Meta-Audit: 104 passed, 0 failed ===
normal_proof_meta_audit: PASS
```

**Status**: ✅ PASS (104/104 checks)

**How to Run**:
```bash
./scripts/normal-proof-meta-audit.sh
echo "Exit code: $?"  # Should be 0
```

**Duration**: ~5 seconds

---

### Proof 2: Dashboard-Snapshot-API-Proof

**Command**: `./scripts/dashboard-snapshot-api-proof.sh`

**Purpose**: Live HTTP endpoint validation for snapshot API (19 assertions).

**Expected Output**:
```
=== Dashboard Snapshot API Proof ===
Starting dashboard server on dynamic port...
  PASS: server starts and listens
  PASS: /api/tools/snapshots/status endpoint exists
  ...
  PASS: GET /api/tools/snapshots/read?id=<ID> returns safe JSON
  PASS: 19/19 assertions pass
  PASS: no secrets in responses
  PASS: no path leakage in responses

Stopping dashboard server...

=== Dashboard Snapshot API Proof: 19 passed, 0 failed ===
dashboard_snapshot_api_proof: PASS
```

**Status**: ✅ PASS (19/19 assertions)

**How to Run**:
```bash
./scripts/dashboard-snapshot-api-proof.sh
echo "Exit code: $?"  # Should be 0
```

**Duration**: ~10 seconds

**Key Assertions**:
- Server runs on free dynamic port (fallback: 19234)
- JSON structure validation (status, data, error fields)
- No hardcoded paths in responses
- No plaintext secrets (sk-, AIza-, ghp-, private keys)
- Response byte count validation (capped for large sources)
- Safe error messages (no full output, no .env access)

---

### Proof 3: Compact-Snapshot-Store-Proof

**Command**: `CORTEX_BIN=target/debug/cortex ./scripts/compact-snapshot-store-proof.sh`

**Purpose**: Snapshot creation, storage, and compaction validation (25 assertions).

**Expected Output**:
```
=== Compact Snapshot Store Proof ===
Creating temp isolated environment...
  PASS: temp CORTEX_DATA_DIR created
  PASS: snapshot create succeeds
  ...
  PASS: compacted JSON is valid
  PASS: 25/25 assertions pass

Cleaning up...

=== Compact Snapshot Store: 25 passed, 0 failed ===
compact_snapshot_store_proof: PASS
```

**Status**: ✅ PASS (25/25 assertions)

**How to Run**:
```bash
CORTEX_BIN=target/debug/cortex ./scripts/compact-snapshot-store-proof.sh
echo "Exit code: $?"  # Should be 0
```

**Duration**: ~15 seconds

**Key Validations**:
- Snapshot storage in SQLite
- Byte metrics separated (source, response, compact_json)
- Prune count tracking
- Compaction reduces size
- No secrets leaked in stored data

---

### Proof 4: MCP-IDE-Dogfood-Proof

**Command**: `./scripts/mcp-ide-dogfood-proof.sh`

**Purpose**: MCP integration validation (28 assertions).

**Expected Output**:
```
=== MCP IDE Dogfood Proof ===
Starting MCP server...
  PASS: MCP server starts
  PASS: 28/28 MCP assertions pass
  PASS: snapshot_size_policy enforced
  PASS: mixed-source policy (large: bounded, metadata: allowed)
  PASS: response safety capped

Stopping MCP server...

=== MCP IDE Dogfood: 28 passed, 0 failed ===
mcp_ide_dogfood_proof: PASS
```

**Status**: ✅ PASS (28/28 assertions)

**How to Run**:
```bash
./scripts/mcp-ide-dogfood-proof.sh
echo "Exit code: $?"  # Should be 0
```

**Duration**: ~10 seconds

**Key Validations**:
- MCP resource invocation
- Snapshot safety policy enforcement
- Mixed-source handling (large sources bounded, metadata allowed)
- Response byte limits

---

### Proof 5: Release-Preflight-Check

**Command**: `./scripts/release-preflight-check.sh`

**Purpose**: Dry-run packaging validation WITHOUT publishing (19 checks).

**Expected Output**:
```
=== Release Preflight Check ===

--- Git State ---
  PASS: working tree clean
  PASS: on main branch
  PASS: HEAD synced with origin/main
  WARN: release tags exist (v0.1.0-alpha.1 v0.1.0-alpha.2)

--- Required Proofs ---
  PASS: cortex binary available
  PASS: normal-proof-meta-audit passes
  PASS: normal-verify --fast passes

--- Required Documentation ---
  PASS: README.md exists
  PASS: docs/release-candidate-readiness.md exists
  PASS: docs/alpha-known-limitations.md exists
  PASS: docs/github-release-draft-v0.1.0-alpha-next.md exists
  PASS: docs/agent-kickoff.md exists
  PASS: project-vision.md exists

--- Code-Review Bundle ---
  PASS: code-review bundle generates
  PASS: code-review bundle is clean (no artifacts)
  PASS: bundle size: 3.0K, paths: ~2

--- Environment Gates (Release Mode) ---
  PASS: CORTEX_ENABLE_REAL_PROVIDERS disabled
  PASS: CORTEX_ENABLE_REAL_EXECUTION disabled
  PASS: CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD disabled
  PASS: CORTEX_RELEASE_MODE disabled

--- Release Readiness Summary ---
Normal-mode readiness: 97-98%
Alpha-release readiness: 93-95%
Publish readiness: waiting for approval

Preflight status: READY FOR PUBLISH APPROVAL
Confidence level: high

=== Release Preflight Check: 19 passed, 0 failed, 1 warned ===
release_preflight_check: READY FOR APPROVAL
```

**Status**: ✅ READY FOR APPROVAL (19/19 checks)

**How to Run**:
```bash
./scripts/release-preflight-check.sh
echo "Exit code: $?"  # Should be 0
```

**Duration**: ~90 seconds

**JSON Mode**:
```bash
./scripts/release-preflight-check.sh --json | jq '.status'
# Output: "ready_for_approval"
```

---

### Proof 6: Live-Provider-RC-Checklist (Optional)

**Command**: `./scripts/live-provider-rc-checklist.sh`

**Purpose**: Provider availability check (skipped by default, runs only if gates enabled).

**Default Output**:
```
=== Live Provider RC Checklist ===
Status: SKIPPED (env gates disabled by default)

Environment Gates:
  CORTEX_ENABLE_REAL_PROVIDERS: false
  CORTEX_ENABLE_REAL_EXECUTION: false
  CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD: false
```

**Status**: ✅ SKIPPED (safe default)

**How to Enable (Testing Only)**:
```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true
export CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true
./scripts/live-provider-rc-checklist.sh --run-live
echo "Exit code: $?"  # Should be 0 if providers available
```

**JSON Mode**:
```bash
./scripts/live-provider-rc-checklist.sh --json | jq '.status'
# Output: "skipped" (normal) or "pass" (if run-live enabled)
```

---

## TypeScript Validation

### Type Checking: Dashboard UI

**Command**: `cd apps/web && npm run typecheck`

**Purpose**: TypeScript compilation check (no runtime).

**Expected Output**:
```
No errors found
```

**Status**: ✅ PASS

**How to Run**:
```bash
cd apps/web && npm run typecheck
echo "Exit code: $?"  # Should be 0
```

---

## Complete Verification Sequence

Run this to validate all release-readiness proofs:

```bash
#!/bin/bash
set -e

echo "=== Complete Release Readiness Verification ==="
echo ""

echo "1. Self-tests..."
./scripts/normal-proof-meta-audit.sh --self-test
./scripts/release-preflight-check.sh --self-test

echo ""
echo "2. Fast path..."
./scripts/normal-verify.sh --fast --serial-rust

echo ""
echo "3. Full proofs..."
./scripts/normal-proof-meta-audit.sh
./scripts/dashboard-snapshot-api-proof.sh
./scripts/compact-snapshot-store-proof.sh
./scripts/mcp-ide-dogfood-proof.sh
./scripts/release-preflight-check.sh

echo ""
echo "4. TypeScript..."
cd apps/web && npm run typecheck
cd ../..

echo ""
echo "5. Optional: Live providers (if gates enabled)"
./scripts/live-provider-rc-checklist.sh

echo ""
echo "=== ALL PROOFS COMPLETE ==="
echo "If all passed, ready for publish approval."
```

---

## Release Decision Checklist

**Before approving publish**:

- [ ] All self-test proofs PASS (meta-audit, preflight-check)
- [ ] Fast path PASS (normal-verify --fast)
- [ ] All 6 full proofs PASS
- [ ] TypeScript type checking PASS
- [ ] Dashboard snapshot API PASS (19/19 assertions)
- [ ] Compact snapshot store PASS (25/25 assertions)
- [ ] MCP IDE integration PASS (28/28 assertions)
- [ ] Release preflight READY (19/19 checks, synced with origin/main)
- [ ] All required docs exist (readiness, limitations, release draft, agent kickoff, vision)
- [ ] Git state clean (no uncommitted changes, synced with main)
- [ ] Environment gates properly disabled (safe defaults)
- [ ] No forbidden artifacts in code-review bundle

**If ALL checks pass**: Safe to approve and publish.

---

## Readiness Confidence Scale

| Component | Normal Mode | Alpha Mode | Notes |
|-----------|-----------|-----------|-------|
| Dashboard API | ✅ 100% | ✅ 100% | Live HTTP proof (19 assertions) |
| Compact Store | ✅ 100% | ✅ 100% | SQLite WAL + size policy (25 assertions) |
| MCP Integration | ✅ 100% | ✅ 100% | Resource safety + policy (28 assertions) |
| Proof Infrastructure | ✅ 100% | ✅ 100% | Meta-audit self-test (104 checks) |
| Packaging | ✅ 100% | ✅ 100% | Preflight dry-run (19 checks) |
| Documentation | ✅ 100% | ✅ 100% | All required docs present |
| **Overall Readiness** | **97-98%** | **93-95%** | Awaiting publish approval |

---

## Artifact Generation

**Final RC Bundle** (generated locally, NOT published):

```bash
BASE_REF=HEAD ./scripts/package-code-review-bundle.sh
```

Expected output:
- Bundle: `cortex-partner-code-review-<SHA>.zip`
- Size: ~3-5 KB
- Contents: Patch, changed files, manifest
- Artifacts: None (target/, node_modules/, dist/ excluded)

---

## Post-Publish Verification

After publishing (if approved), verify:

- [ ] GitHub Release published with correct tag (v0.1.0-alpha.3 or later)
- [ ] Release notes match expected format
- [ ] All artifacts accessible
- [ ] Signature verification passes (if enabled)

---

**Document Version**: Phase 1.85D-V2 Final  
**Last Updated**: Release-Prep Batch, MODULE 3  
**Status**: Ready for Release Approval Decision
