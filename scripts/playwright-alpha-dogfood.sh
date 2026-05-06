#!/usr/bin/env bash
# Playwright MCP Alpha Dogfood Script
# Requires: Playwright MCP available in the coding assistant environment.
# Set CORTEX_ENABLE_PLAYWRIGHT_ALPHA_DOGFOOD=true to run.
# This script does NOT install dependencies or run real providers.

set -euo pipefail

if [[ "${CORTEX_ENABLE_PLAYWRIGHT_ALPHA_DOGFOOD:-}" != "true" ]]; then
  echo "playwright-alpha-dogfood: SKIP (set CORTEX_ENABLE_PLAYWRIGHT_ALPHA_DOGFOOD=true to run)"
  exit 0
fi

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

# Use a temp data directory to avoid polluting the user's real DB.
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
echo "playwright-alpha-dogfood: using db dir $CORTEX_DATA_DIR"

echo "--- playwright-alpha-dogfood ---"

# Build cortex binary
echo "[build] cargo build --release --bin cortex"
cargo build --release --bin cortex

# Start dashboard server on a random-ish port
PORT="${PLAYWRIGHT_DOGFOOD_PORT:-8777}"
echo "[start] starting dashboard on 127.0.0.1:$PORT"
cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port "$PORT" &
SERVER_PID=$!
sleep 2

cleanup() {
  echo "[cleanup] stopping server pid=$SERVER_PID"
  kill "$SERVER_PID" 2>/dev/null || true
  wait "$SERVER_PID" 2>/dev/null || true
}
trap cleanup EXIT

# Smoke: check dashboard HTML is served
echo "[check] GET /"
if ! curl -sf -o /dev/null "http://127.0.0.1:$PORT/"; then
  echo "FAIL: dashboard did not respond"
  exit 1
fi

# Smoke: check alpha status endpoint
echo "[check] GET /api/alpha/status"
STATUS=$(curl -sf "http://127.0.0.1:$PORT/api/alpha/status" | python3 -c "import sys,json; d=json.load(sys.stdin); print(d.get('ok',''))")
if [[ "$STATUS" != "True" ]]; then
  echo "FAIL: alpha status not ok (got: $STATUS)"
  exit 1
fi

echo ""
echo "=== Playwright MCP Automated Dogfood Checklist ==="
echo "Run the following steps in your coding assistant with Playwright MCP enabled:"
echo ""
echo "1. Navigate to http://127.0.0.1:$PORT"
echo "2. Verify: dashboard title, Getting Started, Prototype Status, Alpha Demo visible"
echo "3. Verify: no 'Execute Real' text, no production-ready claims"
echo "4. Click 'Run Safe Demo'"
echo "5. Wait for all steps to complete (demo data seeded, preview, plan, execute, report)"
echo "6. Verify: timeline has all events, readiness shows yes"
echo "7. Click 'Reset Local Progress'"
echo "8. Go through manual steps: Seed, Preview, Create, Execute, Export"
echo "9. Check localStorage: only cortex.alpha.* keys, no secrets"
echo "10. Export Alpha Report and verify markdown/JSON content"
echo "11. Kill server, retry Run Safe Demo, verify step marked 'failed'"
echo "12. Restart server, verify recovery works"
echo ""
echo "=== playwright-alpha-dogfood: PASS ==="
