#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
WARN=0

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }
warn() { echo "  WARN: $1"; WARN=$((WARN + 1)); }

snapshot_release_artifacts() {
  find . -maxdepth 1 -type f \( -name '*source.zip' -o -name '*review-artifacts*.zip' \) -print | sort
}

echo "=== Normal Verify Harness Self Test ==="

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

BEFORE_RELEASE_ARTIFACTS="$(snapshot_release_artifacts)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "--- run-with-timeout self-test ---"
if python3 scripts/run-with-timeout.py --self-test; then
  pass "run-with-timeout self-test"
else
  fail "run-with-timeout self-test"
fi

echo "--- normal verify fast skip-web ---"
HARNESS_OUTPUT="$TMP_DIR/normal-verify.out"
set +e
./scripts/normal-verify.sh --fast --skip-web --log-dir "$TMP_DIR/logs" --summary-json "$TMP_DIR/summary.json" 2>&1 | tee "$HARNESS_OUTPUT"
HARNESS_RC=${PIPESTATUS[0]}
set -e

if [[ "$HARNESS_RC" -eq 0 ]]; then
  pass "normal-verify --fast --skip-web"
else
  fail "normal-verify --fast --skip-web"
fi

if grep -q "=== Normal Verify Summary ===" "$HARNESS_OUTPUT"; then
  pass "summary printed"
else
  fail "summary printed"
fi

if find "$TMP_DIR/logs" -type f -name '*.log' | grep -q .; then
  pass "step logs created"
else
  fail "step logs created"
fi

if [[ -f "$TMP_DIR/summary.json" ]]; then
  pass "summary json file created"
else
  fail "summary json file created"
fi

if python3 - "$TMP_DIR/summary.json" <<'PY'
import json
import pathlib
import sys

summary_path = pathlib.Path(sys.argv[1])
payload = json.loads(summary_path.read_text(encoding='utf-8'))
assert payload['status'] == 'PASS'
assert payload['steps']
for step in payload['steps']:
    assert isinstance(step['label'], str) and step['label']
    assert isinstance(step['status'], str) and step['status']
    assert isinstance(step['elapsed_seconds'], (int, float))
    log_path = pathlib.Path(step['log_path'])
    assert step['log_path']
    assert log_path.exists()
PY
then
  pass "summary json contents"
else
  fail "summary json contents"
fi

echo "--- deliberate timeout ---"
TIMEOUT_LOG="$TMP_DIR/timeout.log"
set +e
python3 scripts/run-with-timeout.py --timeout 1 --log "$TIMEOUT_LOG" --label timeout-self-test -- python3 -c "import time; time.sleep(2)"
TIMEOUT_RC=$?
set -e

if [[ "$TIMEOUT_RC" -eq 124 ]]; then
  pass "timeout exits 124"
else
  fail "timeout exits 124"
fi

if [[ -f "$TIMEOUT_LOG" ]]; then
  pass "timeout log created"
else
  fail "timeout log created"
fi

if [[ "$(snapshot_release_artifacts)" == "$BEFORE_RELEASE_ARTIFACTS" ]]; then
  pass "no release artifacts"
else
  fail "no release artifacts"
fi

echo ""
echo "=== Normal Verify Harness Self Test: $PASS passed, $FAIL failed, $WARN warned ==="
[ "$FAIL" -eq 0 ] || exit 1