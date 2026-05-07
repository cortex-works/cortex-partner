#!/usr/bin/env bash
# v0.1 Browser Dashboard Acceptance Tests (Real Playwright)
# Requires: @playwright/test, chromium installed, dashboard server
# Set CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true to run

set -euo pipefail

PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }

if [[ "${CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE:-}" != "true" ]]; then
  echo "v0.1-browser-acceptance: SKIP (set CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true)"
  exit 0
fi

echo "=== v0.1 Browser Acceptance (Playwright) ==="

PROJECT_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
PORT="${V01_BROWSER_PORT:-8791}"
export CORTEX_DASHBOARD_TEST_URL="http://127.0.0.1:${PORT}"

echo "[temp dir: $CORTEX_DATA_DIR]"
echo "[server: $CORTEX_DASHBOARD_TEST_URL]"
export CORTEX_CONFIG_PATH="$PROJECT_ROOT/config/default-providers.json"

# Check playwright browsers
echo "--- check browsers ---"
if ! npx playwright install --dry-run chromium 2>/dev/null | grep -q "chromium"; then
  cd "$PROJECT_ROOT/apps/web" && npx playwright install chromium 2>&1
fi
pass "playwright chromium available"

# Build web frontend and server
echo "--- build ---"
cd "$PROJECT_ROOT"
cargo build --release --bin cortex >/dev/null 2>&1
cd "$PROJECT_ROOT/apps/web"
npm run build >/dev/null 2>&1
pass "build"

# Start server
echo "--- start server ---"
"$PROJECT_ROOT/target/release/cortex" dashboard serve --host 127.0.0.1 --port "$PORT" &
SERVER_PID=$!
sleep 3
cleanup() {
  kill "$SERVER_PID" 2>/dev/null || true
  wait "$SERVER_PID" 2>/dev/null || true
}
trap cleanup EXIT

if ! curl -sf "$CORTEX_DASHBOARD_TEST_URL/" >/dev/null 2>&1; then
  fail "server failed to start"
  exit 1
fi
pass "server started"

# Run Playwright tests
echo "--- playwright tests ---"
cd "$PROJECT_ROOT/apps/web"
if npx playwright test --config playwright.config.ts 2>&1; then
  pass "playwright tests"
else
  fail "playwright tests"
fi

echo ""
echo "=== Browser Acceptance: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
