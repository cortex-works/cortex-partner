#!/usr/bin/env bash
# UI Screenshot Overview
# Default: SKIP unless CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true
set -euo pipefail
if [[ "${CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW:-}" != "true" ]]; then
  echo "ui-screenshot-overview: SKIP (set CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true)"
  exit 0
fi
echo "=== UI Screenshot Overview ==="
PROJECT_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
export CORTEX_DASHBOARD_TEST_URL="http://127.0.0.1:8792"
ARTIFACT_DIR="$PROJECT_ROOT/artifacts/ui-overview"
mkdir -p "$ARTIFACT_DIR"

echo "[temp dir: $CORTEX_DATA_DIR]"
echo "[artifacts: $ARTIFACT_DIR]"

cargo build --release --bin cortex >/dev/null 2>&1
(cd "$PROJECT_ROOT/apps/web" && npm run build >/dev/null 2>&1) || true

export CORTEX_CONFIG_PATH="$PROJECT_ROOT/config/default-providers.json"
"$PROJECT_ROOT/target/release/cortex" dashboard serve --host 127.0.0.1 --port 8792 &
SERVER_PID=$!
sleep 3
cleanup() { kill "$SERVER_PID" 2>/dev/null || true; wait "$SERVER_PID" 2>/dev/null || true; }
trap cleanup EXIT

if ! curl -sf "$CORTEX_DASHBOARD_TEST_URL/" >/dev/null 2>&1; then echo "Server failed"; exit 1; fi

echo "--- capturing screenshots ---"
cd "$PROJECT_ROOT/apps/web"

screenshot() {
  local name="$1" url="${2:-/}"
  npx playwright screenshot --browser chromium "$CORTEX_DASHBOARD_TEST_URL$url" "$ARTIFACT_DIR/$name" 2>/dev/null && echo "  $name" || echo "  FAIL: $name (install: npx playwright install chromium)"
}

screenshot "01-home.png" "/"
screenshot "02-provider-models.png" "/#provider-models"
screenshot "03-dynamic-tools.png" "/#dynamic-tools-panel"
screenshot "04-partner-routing.png" "/#partner-routing"
screenshot "05-token-reduction.png" "/#token-reduction"
screenshot "06-provider-parity.png" "/#provider-parity"
screenshot "07-local-data.png" "/#local-data"

echo "--- verifying screenshots ---"
FAILED=0
for png in 01-home.png 02-provider-models.png 03-dynamic-tools.png 04-partner-routing.png 05-token-reduction.png 06-provider-parity.png 07-local-data.png; do
  FP="$ARTIFACT_DIR/$png"
  if [ -f "$FP" ] && [ -s "$FP" ]; then
    echo "  OK: $FP ($(ls -lh "$FP" | awk '{print $5}'))"
  else
    echo "  FAIL: $png missing or empty"
    FAILED=1
  fi
done
if [ "$FAILED" -eq 1 ]; then
  echo "ERROR: Some screenshots are missing. Run with Playwright MCP or npx playwright."
  echo "Install: cd apps/web && npx playwright install chromium"
  exit 1
fi
echo "=== All screenshots verified: $ARTIFACT_DIR ==="
