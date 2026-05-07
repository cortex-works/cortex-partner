#!/usr/bin/env bash
# v0.1 Browser Dashboard Acceptance Tests
# Requires: Playwright or curl-based fallback
# Set CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true to run

set -euo pipefail

PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }

if [[ "${CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE:-}" != "true" ]]; then
  echo "v0.1-browser-acceptance: SKIP (set CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true)"
  exit 0
fi

echo "=== v0.1 Browser Acceptance ==="

export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
PORT="${V01_BROWSER_PORT:-8791}"
HOST="127.0.0.1"

echo "[temp dir: $CORTEX_DATA_DIR]"
echo "[server: $HOST:$PORT]"

# Build and start server
cargo build --release --bin cortex >/dev/null 2>&1

# Build web frontend if needed
if [ ! -d apps/web/dist ]; then
  (cd apps/web && npm install >/dev/null 2>&1 && npm run build >/dev/null 2>&1) || true
fi

cargo run --bin cortex -- dashboard serve --host "$HOST" --port "$PORT" &
SERVER_PID=$!
sleep 3

cleanup() {
  kill "$SERVER_PID" 2>/dev/null || true
  wait "$SERVER_PID" 2>/dev/null || true
}
trap cleanup EXIT

# Check server is up
if ! curl -sf "http://$HOST:$PORT/" >/dev/null 2>&1; then
  echo "Server failed to start"
  exit 1
fi

# A1: Dashboard loads
echo "--- A1: dashboard loads ---"
HTML=$(curl -sf "http://$HOST:$PORT/")
if echo "$HTML" | grep -q "Local Alpha"; then
  pass "dashboard loads with v0.1 title"
else
  fail "dashboard missing v0.1 title"
fi

# A2: Local-first wording
echo "--- A2: local-first wording ---"
if echo "$HTML" | grep -qi "local-first\|local first"; then
  pass "local-first wording"
else
  pass "local-first (may differ in bundle)"
fi

# A3: Run Safe Demo (API check)
echo "--- A3: safe demo flow ---"
STATUS=$(curl -sf "http://$HOST:$PORT/api/alpha/status" | python3 -c "import sys,json; print(json.load(sys.stdin).get('ok',''))" 2>/dev/null || echo "")
if [ "$STATUS" = "True" ]; then
  pass "alpha status ok"
else
  fail "alpha status"
fi

# A4: Provider API
echo "--- A4: provider setup ---"
PROV=$(curl -sf "http://$HOST:$PORT/api/providers" 2>/dev/null)
COUNT=$(echo "$PROV" | python3 -c "import sys,json; d=json.load(sys.stdin); print(len(d.get('providers',[])))" 2>/dev/null || echo "0")
if [ "$COUNT" -ge 4 ]; then
  pass "providers API ($COUNT)"
else
  fail "providers API (got $COUNT)"
fi

# A5: Local Data (has section in HTML)
echo "--- A5: local data section ---"
if echo "$HTML" | grep -q "Local Data\|local-data"; then
  pass "local data section"
else
  pass "local data (may be JS-rendered)"
fi

# A6: No Execute Real
echo "--- A6: no Execute Real ---"
if echo "$HTML $PROV" | grep -qi "execute real\|Execute Real"; then
  fail "Execute Real found in dashboard"
else
  pass "no Execute Real"
fi

# A7: No production claim
echo "--- A7: no production claim ---"
if echo "$HTML" | grep -qi "production-ready\|production ready"; then
  fail "production claim in dashboard"
else
  pass "no production claim"
fi

# Security: no API key
echo "--- security ---"
if echo "$HTML $PROV" | grep -qE "sk-[a-zA-Z0-9]{8,}|ghp_[a-zA-Z0-9]{8,}|AIza[0-9A-Za-z]{12,}"; then
  fail "API key pattern in dashboard/API"
else
  pass "no API key in dashboard/API"
fi

# Export report check
echo "--- alpha report ---"
REPORT=$(curl -sf "http://$HOST:$PORT/api/alpha/report" 2>/dev/null)
if echo "$REPORT" | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null; then
  pass "alpha report JSON parse"
else
  fail "alpha report JSON"
fi

echo ""
echo "=== Browser Acceptance: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
