#!/usr/bin/env bash
set -uo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0

# Verify CORTEX_BIN is set or use default
CORTEX_BIN="${CORTEX_BIN:-target/debug/cortex}"

if [[ ! -f "$CORTEX_BIN" ]]; then
  echo "ERROR: cortex binary not found at $CORTEX_BIN"
  exit 1
fi

pass() {
  echo "  PASS: $1"
  ((PASS++)) || true
}

fail() {
  echo "  FAIL: $1"
  ((FAIL++)) || true
}

# Test 1: CLI snapshot-status returns JSON
echo "=== CLI snapshot-status ==="
output=$($CORTEX_BIN tools snapshot-status --json 2>&1) || true
if echo "$output" | jq -e '.total_snapshots' >/dev/null 2>&1; then
  pass "snapshot-status returns JSON with total_snapshots"
else
  fail "snapshot-status JSON missing total_snapshots"
fi

# Test 2: CLI snapshot-list returns JSON
echo "=== CLI snapshot-list ==="
output=$($CORTEX_BIN tools snapshot-list --json 2>&1) || true
if echo "$output" | jq '.' >/dev/null 2>&1; then
  pass "snapshot-list returns valid JSON"
else
  fail "snapshot-list JSON invalid"
fi

# Test 3: TypeScript type safety for snapshot API
echo "=== TypeScript snapshot API types ==="
if (cd apps/web && npm run typecheck >/dev/null 2>&1); then
  pass "snapshot types pass TypeScript check"
else
  fail "snapshot types fail TypeScript check"
fi

# Test 4: No hardcoded secrets in snapshot code
echo "=== Security checks ==="
# Check for actual secret patterns like sk-..., api_key="...", password="..."
if ! grep -E '(sk-|"[a-zA-Z0-9_-]{20,}"|api_key.*=.*"[^"]+"|(password|secret).*=.*"[^"]+")' cortex-cli/src/dashboard_api/handlers.rs | grep -i snapshot >/dev/null 2>&1; then
  pass "snapshot handlers have no obvious hardcoded secrets"
else
  fail "snapshot handlers may contain hardcoded secrets"
fi

# Summary
echo ""
echo "=== Snapshot Dashboard API Proof Summary ==="
echo "Passed: $PASS"
echo "Failed: $FAIL"

if [[ $FAIL -eq 0 ]]; then
  echo "[dashboard-snapshot-api-proof.sh] PASS"
  exit 0
else
  echo "[dashboard-snapshot-api-proof.sh] FAIL ($FAIL failures)"
  exit 1
fi

