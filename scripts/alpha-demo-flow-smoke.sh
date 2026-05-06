#!/usr/bin/env bash
set -euo pipefail

# Alpha demo flow smoke test (API-level)
# Uses a running dashboard server by default.
# If CORTEX_ALPHA_SMOKE_START_SERVER=true, this script starts a temporary
# dashboard server backed by a temporary CORTEX_DATA_DIR.
# Skips unless CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true is set

if [[ "${CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE:-false}" != "true" ]]; then
  echo "alpha-demo-flow-smoke: SKIP (set CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true to run)"
  exit 0
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BASE="${CORTEX_DASHBOARD_URL:-http://127.0.0.1:8787}"
START_SERVER="${CORTEX_ALPHA_SMOKE_START_SERVER:-false}"

SMOKE_TMP_DIR=""
SERVER_LOG=""
SERVER_PID=""

cleanup() {
  if [[ -n "$SERVER_PID" ]]; then
    kill "$SERVER_PID" >/dev/null 2>&1 || true
  fi
  if [[ -n "$SMOKE_TMP_DIR" ]]; then
    rm -rf "$SMOKE_TMP_DIR"
  fi
}

wait_for_server() {
  local attempts=40
  local i=0
  while [[ $i -lt $attempts ]]; do
    if curl -sf "$BASE/api/alpha/status" >/dev/null; then
      return 0
    fi
    i=$((i + 1))
    sleep 0.25
  done
  return 1
}

if [[ "$START_SERVER" == "true" ]]; then
  CORTEX_BIN="${CORTEX_BIN:-$REPO_ROOT/target/debug/cortex}"
  SMOKE_TMP_DIR=$(mktemp -d)
  SERVER_LOG="$SMOKE_TMP_DIR/alpha-demo-flow-server.log"
  export CORTEX_DATA_DIR="$SMOKE_TMP_DIR"
  trap cleanup EXIT

  if [[ ! -x "$CORTEX_BIN" ]]; then
    echo "alpha-demo-flow-smoke: FAIL (binary not found: $CORTEX_BIN)"
    echo "hint: run 'cargo build --bin cortex' or set CORTEX_BIN"
    exit 1
  fi

  echo "alpha-demo-flow-smoke: starting temporary dashboard server"
  "$CORTEX_BIN" dashboard serve --host 127.0.0.1 --port 8787 >"$SERVER_LOG" 2>&1 &
  SERVER_PID=$!
  if ! wait_for_server; then
    echo "alpha-demo-flow-smoke: server failed to start"
    if [[ -f "$SERVER_LOG" ]]; then
      cat "$SERVER_LOG"
    fi
    exit 1
  fi
fi

request_json() {
  local method="$1"
  local url="$2"
  local body="${3:-}"

  if [[ -n "$body" ]]; then
    curl -sf -X "$method" -H "Content-Type: application/json" -d "$body" "$url"
  else
    curl -sf -X "$method" -H "Content-Type: application/json" "$url"
  fi
}

assert_base_contract() {
  local payload="$1"
  if echo "$payload" | grep -q "SECRET_SHOULD_NOT_APPEAR"; then
    echo "alpha-demo-flow-smoke: FAIL (secret sentinel leaked in API payload)"
    exit 1
  fi
  echo "$payload" | python3 -c "
import json,sys
d=json.load(sys.stdin)
assert d.get('ok') is True, f'ok not true: {d}'
mode=d.get('execution_mode')
if mode is not None:
    assert mode=='mock_only', f'execution_mode must be mock_only, got: {mode}'
prompt=d.get('prompt_execution')
if prompt is not None:
    assert prompt is False, f'prompt_execution must be false, got: {prompt}'
"
}

check_json() {
  local label="$1"
  local method="$2"
  local url="$3"
  local body="${4:-}"
  echo -n "  $label ... "
  local out
  out=$(request_json "$method" "$url" "$body")
  assert_base_contract "$out"
  echo "ok"
}

echo "=== alpha-demo-flow-smoke ==="
check_json "GET /api/alpha/status" "GET" "$BASE/api/alpha/status"
check_json "GET /api/alpha/report" "GET" "$BASE/api/alpha/report"
check_json "GET /api/alpha/demo-data/status" "GET" "$BASE/api/alpha/demo-data/status"
check_json "POST /api/alpha/demo-data/seed" "POST" "$BASE/api/alpha/demo-data/seed"
check_json "POST /api/alpha/demo-data/seed (idempotent)" "POST" "$BASE/api/alpha/demo-data/seed"
check_json "POST /api/alpha/demo-flow/preview" "POST" "$BASE/api/alpha/demo-flow/preview"

echo -n "  POST /api/alpha/demo-flow/create-plan ... "
CREATE_PLAN_JSON=$(request_json "POST" "$BASE/api/alpha/demo-flow/create-plan")
assert_base_contract "$CREATE_PLAN_JSON"
PLAN_ID=$(echo "$CREATE_PLAN_JSON" | python3 -c "
import json,sys
d=json.load(sys.stdin)
plan_id=d.get('plan_id')
assert isinstance(plan_id,str) and plan_id, f'plan_id missing: {d}'
status=d.get('status')
assert status in ('planned','pending'), f'unexpected status: {status}'
selected=d.get('selected_partners_count')
assert isinstance(selected,int) and selected > 0, f'selected_partners_count must be >0 after seed: {d}'
print(plan_id)
")
echo "ok ($PLAN_ID)"

echo -n "  POST /api/alpha/demo-flow/execute-mock (with plan_id) ... "
EXECUTE_JSON=$(request_json "POST" "$BASE/api/alpha/demo-flow/execute-mock" "{\"plan_id\":\"$PLAN_ID\"}")
assert_base_contract "$EXECUTE_JSON"
echo "$EXECUTE_JSON" | python3 -c "
import json,sys
d=json.load(sys.stdin)
assert d.get('plan_id') == '$PLAN_ID', f'plan_id mismatch: {d}'
assert d.get('status') == 'done', f'execute status not done: {d}'
assert d.get('real_provider_execution') is False, f'real provider execution must be false: {d}'
"
echo "ok"

echo -n "  POST /api/alpha/demo-flow/execute-mock (idempotent) ... "
EXECUTE_AGAIN_JSON=$(request_json "POST" "$BASE/api/alpha/demo-flow/execute-mock" "{\"plan_id\":\"$PLAN_ID\"}")
assert_base_contract "$EXECUTE_AGAIN_JSON"
echo "$EXECUTE_AGAIN_JSON" | python3 -c "
import json,sys
d=json.load(sys.stdin)
assert d.get('plan_id') == '$PLAN_ID', f'plan_id mismatch on second execute: {d}'
assert d.get('status') == 'done', f'second execute status not done: {d}'
"
echo "ok"

check_json "POST /api/alpha/demo-data/clear" "POST" "$BASE/api/alpha/demo-data/clear"

echo "=== alpha-demo-flow-smoke: PASS ==="
echo "alpha-demo-flow-smoke summary: status/seed/plan/execute/clear checks passed"
