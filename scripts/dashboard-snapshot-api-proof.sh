#!/usr/bin/env bash
set -uo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
SELF_TEST=false

CORTEX_BIN="${CORTEX_BIN:-target/debug/cortex}"

if [[ "${1:-}" == "--self-test" ]]; then
  SELF_TEST=true
  shift
fi

if [[ ! -f "$CORTEX_BIN" ]] && [[ "$SELF_TEST" != "true" ]]; then
  echo "ERROR: cortex binary not found at $CORTEX_BIN"
  exit 1
fi

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }

SECRET_RE='SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|ghp_[A-Za-z0-9]{20,}'

no_secrets() {
  local text="$1" label="$2"
  if echo "$text" | grep -qE "$SECRET_RE"; then
    fail "$label: response contains secret sentinel"
  else
    pass "$label: no secret markers"
  fi
}

# ============================================================
# Dynamic port selection
# ============================================================
find_free_port() {
  if command -v python3 >/dev/null 2>&1; then
    python3 - <<'PYEOF'
import socket
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.bind(('127.0.0.1', 0))
port = s.getsockname()[1]
s.close()
print(port)
PYEOF
  else
    echo "WARN: python3 not found; falling back to fixed port 19234" >&2
    echo "19234"
  fi
}

test_port_helper() {
  PORT=$(find_free_port)
  if [[ -z "$PORT" ]] || ! [[ "$PORT" =~ ^[0-9]+$ ]]; then
    fail "port helper: could not find free port"
    return 1
  fi
  pass "port helper: found free port $PORT"
  return 0
}

# ============================================================
# Server lifecycle
# ============================================================
if [[ "$SELF_TEST" == "true" ]]; then
  echo "=== Dashboard Snapshot API Proof Self-Test ==="
  test_port_helper
  echo ""
  if [[ $FAIL -eq 0 ]]; then
    echo "=== Self-Test: PASS ==="
    exit 0
  else
    echo "=== Self-Test: FAIL ==="
    exit 1
  fi
fi

PORT=$(find_free_port)
PROOF_TMP=$(mktemp -d)
SERVER_LOG="$PROOF_TMP/dashboard-server.log"
SERVER_PID=""

export CORTEX_DATA_DIR="$PROOF_TMP"
unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

cleanup() {
  if [[ -n "${SERVER_PID:-}" ]]; then
    kill "$SERVER_PID" >/dev/null 2>&1 || true
  fi
  rm -rf "$PROOF_TMP"
}
trap cleanup EXIT

wait_for_server() {
  local attempts=40 i=0
  while [[ $i -lt $attempts ]]; do
    if curl -sf "http://127.0.0.1:$PORT/api/status" >/dev/null 2>&1; then
      return 0
    fi
    i=$((i + 1))
    sleep 0.25
  done
  return 1
}

echo "=== Starting dashboard server on port $PORT ==="
"$CORTEX_BIN" dashboard serve --host 127.0.0.1 --port "$PORT" >"$SERVER_LOG" 2>&1 &
SERVER_PID=$!

if ! wait_for_server; then
  echo "  FAIL: dashboard server did not start within 10 seconds"
  if [[ -f "$SERVER_LOG" ]]; then
    echo "--- server log ---"
    cat "$SERVER_LOG"
  fi
  exit 1
fi
pass "dashboard server started on port $PORT"
echo "dashboard_snapshot_api_port: $PORT"

BASE="http://127.0.0.1:$PORT"

# ============================================================
# Section 1: GET /api/tools/snapshots/status
# ============================================================
echo "=== GET /api/tools/snapshots/status ==="
STATUS_RESP=$(curl -sf "$BASE/api/tools/snapshots/status" 2>&1) || STATUS_RESP=""

if [[ -z "$STATUS_RESP" ]]; then
  fail "snapshot status: no response from endpoint"
else
  if echo "$STATUS_RESP" | jq -e '.total_snapshots' >/dev/null 2>&1; then
    pass "snapshot status: total_snapshots present"
  else
    fail "snapshot status: total_snapshots missing"
  fi

  if echo "$STATUS_RESP" | jq -e '.retained_limit' >/dev/null 2>&1; then
    pass "snapshot status: retained_limit present"
  else
    fail "snapshot status: retained_limit missing"
  fi

  if echo "$STATUS_RESP" | jq -e '.total_compact_json_bytes' >/dev/null 2>&1; then
    pass "snapshot status: total_compact_json_bytes present"
  else
    fail "snapshot status: total_compact_json_bytes missing"
  fi

  if echo "$STATUS_RESP" | jq -e '.generated_at' >/dev/null 2>&1; then
    pass "snapshot status: generated_at present"
  else
    fail "snapshot status: generated_at missing"
  fi

  no_secrets "$STATUS_RESP" "snapshot status"
fi

# ============================================================
# Section 2: GET /api/tools/snapshots/recent?limit=5
# ============================================================
echo "=== GET /api/tools/snapshots/recent?limit=5 ==="
RECENT_RESP=$(curl -sf "$BASE/api/tools/snapshots/recent?limit=5" 2>&1) || RECENT_RESP=""

if [[ -z "$RECENT_RESP" ]]; then
  fail "snapshot recent: no response from endpoint"
else
  if echo "$RECENT_RESP" | jq -e '.ok == true' >/dev/null 2>&1; then
    pass "snapshot recent: ok=true"
  else
    fail "snapshot recent: ok not true"
  fi

  if echo "$RECENT_RESP" | jq -e '.snapshots | arrays' >/dev/null 2>&1; then
    pass "snapshot recent: snapshots is an array"
  else
    fail "snapshot recent: snapshots not an array"
  fi

  if echo "$RECENT_RESP" | jq -e '.count | numbers' >/dev/null 2>&1; then
    pass "snapshot recent: count is a number"
  else
    fail "snapshot recent: count missing or not a number"
  fi

  if echo "$RECENT_RESP" | jq -e '.snapshots | all(.read_mode == "snapshot" and (.read_stability_note | type == "string") and (.compact_json_bytes | type == "number") and (.snapshot_uri | type == "string"))' >/dev/null 2>&1; then
    pass "snapshot recent: persisted snapshot fields are present"
  else
    fail "snapshot recent: persisted snapshot fields missing"
  fi

  no_secrets "$RECENT_RESP" "snapshot recent"
fi

# ============================================================
# Section 3: GET /api/tools/snapshots/recent?limit=999 (cap)
# ============================================================
echo "=== GET /api/tools/snapshots/recent?limit=999 (cap) ==="
CAP_RESP=$(curl -sf "$BASE/api/tools/snapshots/recent?limit=999" 2>&1) || CAP_RESP=""

if echo "$CAP_RESP" | jq -e '.ok == true' >/dev/null 2>&1; then
  pass "snapshot recent limit=999: returns ok (cap applied internally)"
else
  fail "snapshot recent limit=999: unexpected error response"
fi

# ============================================================
# Section 4: GET /api/tools/snapshots/read?id=missing
# ============================================================
echo "=== GET /api/tools/snapshots/read?id=missing ==="
READ_HTTP=$(curl -s -o /dev/null -w "%{http_code}" "$BASE/api/tools/snapshots/read?id=nonexistent-proof-id" 2>&1) || READ_HTTP="000"
READ_RESP=$(curl -s "$BASE/api/tools/snapshots/read?id=nonexistent-proof-id" 2>&1) || READ_RESP=""

if [[ "$READ_HTTP" == "404" ]] || echo "$READ_RESP" | jq -e '.error' >/dev/null 2>&1; then
  pass "snapshot read missing id: returns safe error or 404"
else
  fail "snapshot read missing id: unexpected response (http=$READ_HTTP)"
fi

no_secrets "$READ_RESP" "snapshot read error response"

if echo "$READ_RESP" | grep -q "\.env\|/etc/passwd"; then
  fail "snapshot read error: response leaks path information"
else
  pass "snapshot read error: no path leakage"
fi

# ============================================================
# Section 5: GET /api/tools/snapshots/read (no id param)
# ============================================================
echo "=== GET /api/tools/snapshots/read (no id) ==="
NO_ID_HTTP=$(curl -s -o /dev/null -w "%{http_code}" "$BASE/api/tools/snapshots/read" 2>&1) || NO_ID_HTTP="000"

if [[ "$NO_ID_HTTP" == "400" ]] || [[ "$NO_ID_HTTP" == "422" ]]; then
  pass "snapshot read no id param: returns $NO_ID_HTTP (bad request)"
else
  fail "snapshot read no id param: expected 400/422, got $NO_ID_HTTP"
fi

# ============================================================
# Supporting checks: CLI commands still work
# ============================================================
echo "=== CLI snapshot-status (supporting check) ==="
CLI_OUT=$("$CORTEX_BIN" tools snapshot-status --json 2>&1) || CLI_OUT=""
if echo "$CLI_OUT" | jq -e '.total_snapshots' >/dev/null 2>&1; then
  pass "CLI snapshot-status returns JSON with total_snapshots"
else
  fail "CLI snapshot-status JSON missing total_snapshots"
fi

echo "=== CLI snapshot-list (supporting check) ==="
LIST_OUT=$("$CORTEX_BIN" tools snapshot-list --json 2>&1) || LIST_OUT=""
if echo "$LIST_OUT" | jq '.' >/dev/null 2>&1; then
  pass "CLI snapshot-list returns valid JSON"
else
  fail "CLI snapshot-list JSON invalid"
fi

# ============================================================
# Security: no secrets in snapshot handlers source
# ============================================================
echo "=== Security: snapshot handlers source ==="
if ! grep -E '(sk-|api_key.*=.*"[^"]+"|(password|secret).*=.*"[^"]+")' cortex-cli/src/dashboard_api/handlers.rs | grep -i snapshot >/dev/null 2>&1; then
  pass "snapshot handlers have no obvious hardcoded secrets"
else
  fail "snapshot handlers may contain hardcoded secrets"
fi

# ============================================================
# Summary
# ============================================================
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
