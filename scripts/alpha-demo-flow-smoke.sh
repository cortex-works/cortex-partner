#!/usr/bin/env bash
set -euo pipefail

# Alpha demo flow smoke test (API-level)
# Requires a running dashboard server on localhost:8787
# Skips unless CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true is set

if [[ "${CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE:-false}" != "true" ]]; then
  echo "alpha-demo-flow-smoke: SKIP (set CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true to run)"
  exit 0
fi

BASE="${CORTEX_DASHBOARD_URL:-http://127.0.0.1:8787}"

check_json() {
  local label="$1"
  local url="$2"
  local method="${3:-GET}"
  echo -n "  $label ... "
  local out
  out=$(curl -sf -X "$method" -H "Content-Type: application/json" "$url")
  echo "$out" | python3 -c "
import json,sys
d=json.load(sys.stdin)
assert d.get('ok')==True, f'ok not true: {d}'
mode=d.get('execution_mode')
if mode is not None:
    assert mode=='mock_only', f'execution_mode must be mock_only, got: {mode}'
pe=d.get('prompt_execution')
if pe is not None:
    assert pe==False, f'prompt_execution must be false'
print('ok')
"
}

echo "=== alpha-demo-flow-smoke ==="
check_json "GET /api/alpha/status" "$BASE/api/alpha/status"
check_json "GET /api/alpha/report" "$BASE/api/alpha/report"
check_json "GET /api/alpha/demo-data/status" "$BASE/api/alpha/demo-data/status"
check_json "POST /api/alpha/demo-data/seed" "$BASE/api/alpha/demo-data/seed" "POST"
check_json "POST /api/alpha/demo-data/seed (idempotent)" "$BASE/api/alpha/demo-data/seed" "POST"
check_json "POST /api/alpha/demo-flow/preview" "$BASE/api/alpha/demo-flow/preview" "POST"
check_json "POST /api/alpha/demo-flow/create-plan" "$BASE/api/alpha/demo-flow/create-plan" "POST"
check_json "POST /api/alpha/demo-flow/execute-mock" "$BASE/api/alpha/demo-flow/execute-mock" "POST"
check_json "POST /api/alpha/demo-data/clear" "$BASE/api/alpha/demo-data/clear" "POST"

echo "=== alpha-demo-flow-smoke: PASS ==="
