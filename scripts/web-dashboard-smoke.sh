#!/usr/bin/env bash
set -euo pipefail

echo "=== Web Dashboard Smoke Test ==="

if [ "${CORTEX_ENABLE_WEB_DASHBOARD_SMOKE:-false}" != "true" ]; then
    echo "SKIP: set CORTEX_ENABLE_WEB_DASHBOARD_SMOKE=true to run web dashboard smoke"
    exit 0
fi

ROOT_DIR="$(pwd)"
WEB_DIR="$ROOT_DIR/apps/web"
BIN="$ROOT_DIR/target/release/cortex"
TMPDIR=$(mktemp -d)
PORT="${CORTEX_WEB_DASHBOARD_SMOKE_PORT:-8787}"
HOST="127.0.0.1"
SECRET_LITERAL="SECRET_SHOULD_NOT_APPEAR"

cleanup() {
    if [ -n "${SERVER_PID:-}" ] && kill -0 "$SERVER_PID" 2>/dev/null; then
        kill "$SERVER_PID" >/dev/null 2>&1 || true
        wait "$SERVER_PID" 2>/dev/null || true
    fi
    rm -rf "$TMPDIR"
}
trap cleanup EXIT

if [ ! -d "$WEB_DIR" ]; then
    echo "FAIL: missing apps/web"
    exit 1
fi

if [ "${CORTEX_WEB_SMOKE_INSTALL:-false}" = "true" ]; then
    echo "--- installing web deps ---"
    (cd "$WEB_DIR" && npm install)
else
    if [ ! -d "$WEB_DIR/node_modules" ]; then
        echo "FAIL: missing apps/web/node_modules"
        echo "Set CORTEX_WEB_SMOKE_INSTALL=true to install dependencies during smoke."
        exit 1
    fi
fi

echo "--- npm run check (apps/web) ---"
(cd "$WEB_DIR" && npm run check)
echo "PASS: npm run check"

echo "--- verify benchmark section marker in built bundle ---"
if ! grep -R -q "Benchmark / Partners" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle missing benchmark section marker"
    exit 1
fi
echo "PASS: benchmark section marker found"

echo "--- verify mixed mode section marker in built bundle ---"
if ! grep -R -q "Mixed Mode / Matchmaker" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle missing mixed mode / matchmaker section marker"
    exit 1
fi
echo "PASS: mixed mode section marker found"

echo "--- verify preview-only marker in built bundle ---"
if ! grep -R -q "Preview only - no partner jobs executed" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle missing preview-only marker"
    exit 1
fi
echo "PASS: preview-only marker found"

echo "--- verify execute affordance is not present in built bundle ---"
if grep -R -q "Execute Plan" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle unexpectedly contains Execute Plan affordance"
    exit 1
fi
echo "PASS: execute affordance not present"

echo "--- verify mixed mode execution plan UI markers in built bundle ---"
if ! grep -R -q "Execution Plans" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle missing Execution Plans section marker"
    exit 1
fi
echo "PASS: Execution Plans section marker found"

echo "--- verify create plan confirm check marker in built bundle ---"
if ! grep -R -q "Confirm create" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle missing Confirm create marker"
    exit 1
fi
echo "PASS: Confirm create marker found"

echo "--- verify Execute Mock button marker in built bundle ---"
if ! grep -R -q "Execute Mock" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle missing Execute Mock button marker"
    exit 1
fi
echo "PASS: Execute Mock button marker found"

echo "--- verify Execute Real is absent from built bundle ---"
if grep -R -q "Execute Real" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle unexpectedly contains Execute Real affordance"
    exit 1
fi
echo "PASS: Execute Real absent from bundle"

echo "--- verify Getting Started section marker in built bundle ---"
if ! grep -R -q "Getting Started" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle missing Getting Started section marker"
    exit 1
fi
echo "PASS: Getting Started section marker found"

echo "--- verify Prototype Status section marker in built bundle ---"
if ! grep -R -q "Prototype Status" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle missing Prototype Status section marker"
    exit 1
fi
echo "PASS: Prototype Status section marker found"

echo "--- verify mock-only note in built bundle ---"
if ! grep -R -q "Mock-only\|Mock execution only" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle missing mock-only note"
    exit 1
fi
echo "PASS: mock-only note found"

echo "--- verify sample task buttons present in built bundle ---"
if ! grep -R -q "Summarize document" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle missing sample task button text"
    exit 1
fi
echo "PASS: sample task buttons found"

echo "--- verify real provider execution marked not implemented in built bundle ---"
if ! grep -R -q "not implemented" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle missing not-implemented marker for real execution"
    exit 1
fi
echo "PASS: not-implemented marker found"

echo "--- verify no claim that real provider execution is available in built bundle ---"
if grep -R -q "real provider execution available\|real execution available" "$WEB_DIR/dist/assets"; then
    echo "FAIL: built frontend bundle contains misleading real execution available claim"
    exit 1
fi
echo "PASS: no misleading real execution claim"

echo "--- build cortex binary ---"
cargo build --release --bin cortex >/dev/null
echo "PASS: cargo build --release --bin cortex"

export CORTEX_DATA_DIR="$TMPDIR"
export OPENROUTER_API_KEY="$SECRET_LITERAL"

echo "--- start dashboard server ---"
"$BIN" dashboard serve --host "$HOST" --port "$PORT" >"$TMPDIR/dashboard-server.log" 2>&1 &
SERVER_PID=$!

wait_for_server() {
    local url="$1"
    local retries=60
    while [ "$retries" -gt 0 ]; do
        if curl -sS "$url" >/dev/null 2>&1; then
            return 0
        fi
        retries=$((retries - 1))
        sleep 0.2
    done
    echo "FAIL: dashboard server did not become ready"
    echo "--- server log ---"
    cat "$TMPDIR/dashboard-server.log"
    exit 1
}

wait_for_server "http://$HOST:$PORT/api/status"

request_capture() {
    local path="$1"
    local response
    response=$(curl -sS "http://$HOST:$PORT$path" -w '\n%{http_code}')
    RESPONSE_BODY=$(printf '%s' "$response" | sed '$d')
    RESPONSE_CODE=$(printf '%s' "$response" | tail -n 1)
}

echo "--- GET / (dashboard html) ---"
request_capture "/"
if [ "$RESPONSE_CODE" != "200" ]; then
    echo "FAIL: expected / to return 200, got $RESPONSE_CODE"
    echo "$RESPONSE_BODY"
    exit 1
fi
if ! printf '%s' "$RESPONSE_BODY" | grep -q 'id="app"'; then
    if ! printf '%s' "$RESPONSE_BODY" | grep -q 'Cortex Browser Dashboard'; then
        echo "FAIL: dashboard root does not contain expected app/fallback markers"
        echo "$RESPONSE_BODY"
        exit 1
    fi
fi
if printf '%s' "$RESPONSE_BODY" | grep -F -q "$SECRET_LITERAL"; then
    echo "FAIL: secret literal leaked in root HTML"
    exit 1
fi
echo "PASS: dashboard root html"

echo "--- GET /api/status ---"
request_capture "/api/status"
if [ "$RESPONSE_CODE" != "200" ]; then
    echo "FAIL: expected /api/status to return 200, got $RESPONSE_CODE"
    echo "$RESPONSE_BODY"
    exit 1
fi
if ! printf '%s' "$RESPONSE_BODY" | grep -q '"ok":true'; then
    echo "FAIL: /api/status did not return ok=true"
    echo "$RESPONSE_BODY"
    exit 1
fi
if printf '%s' "$RESPONSE_BODY" | grep -F -q "$SECRET_LITERAL"; then
    echo "FAIL: secret literal leaked in /api/status"
    exit 1
fi
echo "PASS: /api/status"

echo "=== Web Dashboard Smoke Test PASSED ==="
