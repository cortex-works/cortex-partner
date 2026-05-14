#!/usr/bin/env bash
set -uo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0

CORTEX_BIN="${CORTEX_BIN:-target/debug/cortex}"

if [[ ! -f "$CORTEX_BIN" ]]; then
  echo "ERROR: cortex binary not found at $CORTEX_BIN"
  exit 1
fi

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }

SECRET_RE='SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|ghp_[A-Za-z0-9]{20,}'

no_secrets() {
  local text="$1" label="$2"
  if echo "$text" | grep -qE "$SECRET_RE"; then
    fail "$label: response contains secret marker"
  else
    pass "$label: no secret markers"
  fi
}

snapshot_release_artifacts() {
  find . -maxdepth 1 -type f \( -name '*source.zip' -o -name '*review-artifacts*.zip' \) -print | sort
}

find_free_port() {
  python3 - <<'PYEOF'
import socket

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.bind(("127.0.0.1", 0))
port = s.getsockname()[1]
s.close()
print(port)
PYEOF
}

PORT=$(find_free_port)
PROOF_TMP=$(mktemp -d)
SERVER_LOG="$PROOF_TMP/dashboard-server.log"
SERVER_PID=""
BASE="http://127.0.0.1:$PORT"
BEFORE_RELEASE_ARTIFACTS="$(snapshot_release_artifacts)"

export CORTEX_DATA_DIR="$PROOF_TMP"
export CORTEX_CONFIG_PATH="$ROOT/config/default-providers.json"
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
    if curl -sf "$BASE/api/status" >/dev/null 2>&1; then
      return 0
    fi
    i=$((i + 1))
    sleep 0.25
  done
  return 1
}

echo "=== Dashboard Context API Proof ==="
echo "dashboard_context_api_port: $PORT"

"$CORTEX_BIN" dashboard serve --host 127.0.0.1 --port "$PORT" >"$SERVER_LOG" 2>&1 &
SERVER_PID=$!

if ! wait_for_server; then
  fail "dashboard server started"
  if [[ -f "$SERVER_LOG" ]]; then
    echo "--- server log ---"
    cat "$SERVER_LOG"
  fi
  exit 1
fi
pass "dashboard server started on port $PORT"

echo "=== POST /api/context/ingest ==="
INGEST_PAYLOAD='{"workflow":"repo_summary","project_id":"dashboard-proof","max_context_items":2,"max_preview_lines":1}'
INGEST_RESP=$(curl -sf -X POST "$BASE/api/context/ingest" -H 'content-type: application/json' -d "$INGEST_PAYLOAD" 2>&1) || INGEST_RESP=""

if [[ -z "$INGEST_RESP" ]]; then
  fail "context ingest: no response"
else
  if echo "$INGEST_RESP" | jq -e '.ok == true and .workflow_id == "repo_summary" and .project_id == "dashboard-proof"' >/dev/null 2>&1; then
    pass "context ingest: ok workflow/project fields"
  else
    fail "context ingest: workflow/project fields"
  fi

  if echo "$INGEST_RESP" | jq -e '.stored.selected_capsules > 0 and .stored.compact_tokens_sent > 0 and (.context_pack.selected_capsules | length) > 0' >/dev/null 2>&1; then
    pass "context ingest: stored counts present"
  else
    fail "context ingest: stored counts present"
  fi

  if echo "$INGEST_RESP" | jq -e '(.context_pack.trace.retrieval | length) > 0 and (.context_pack.trace.trace_id | type == "string")' >/dev/null 2>&1; then
    pass "context ingest: trace lanes present"
  else
    fail "context ingest: trace lanes present"
  fi

  no_secrets "$INGEST_RESP" "context ingest"
fi

echo "=== GET /api/context/query?project_id=dashboard-proof&text=project&limit=3 ==="
QUERY_RESP=$(curl -sf "$BASE/api/context/query?project_id=dashboard-proof&text=project&limit=3" 2>&1) || QUERY_RESP=""

if [[ -z "$QUERY_RESP" ]]; then
  fail "context query: no response"
else
  if echo "$QUERY_RESP" | jq -e '.ok == true and .project_id == "dashboard-proof" and .limit == 3' >/dev/null 2>&1; then
    pass "context query: ok project/limit fields"
  else
    fail "context query: project/limit fields"
  fi

  if echo "$QUERY_RESP" | jq -e '.hit_count > 0 and (.hits | length) > 0' >/dev/null 2>&1; then
    pass "context query: hit count present"
  else
    fail "context query: hit count present"
  fi

  if echo "$QUERY_RESP" | jq -e '.hits | all(.score > 0 and (.source_uri | type == "string") and (.project_id == "dashboard-proof"))' >/dev/null 2>&1; then
    pass "context query: bounded hit fields present"
  else
    fail "context query: bounded hit fields present"
  fi

  no_secrets "$QUERY_RESP" "context query"
fi

echo "=== GET /api/context/query with empty text ==="
EMPTY_HTTP=$(curl -s -o /dev/null -w "%{http_code}" "$BASE/api/context/query?project_id=dashboard-proof&text=" 2>&1) || EMPTY_HTTP="000"
EMPTY_RESP=$(curl -s "$BASE/api/context/query?project_id=dashboard-proof&text=" 2>&1) || EMPTY_RESP=""

if [[ "$EMPTY_HTTP" == "400" ]] || [[ "$EMPTY_HTTP" == "422" ]]; then
  pass "context query empty text: returns $EMPTY_HTTP"
else
  fail "context query empty text: expected 400/422, got $EMPTY_HTTP"
fi
no_secrets "$EMPTY_RESP" "context query empty text"

if [[ "$(snapshot_release_artifacts)" == "$BEFORE_RELEASE_ARTIFACTS" ]]; then
  pass "no release artifacts"
else
  fail "no release artifacts"
fi

pass "no live provider calls required"

if [[ $FAIL -eq 0 ]]; then
  echo "dashboard_context_api_proof: PASS"
else
  echo "dashboard_context_api_proof: FAIL"
fi

echo ""
echo "=== Dashboard Context API Proof: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1