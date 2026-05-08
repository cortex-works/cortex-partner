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
ARTIFACT_DIR="$PROJECT_ROOT/artifacts/ui-overview"
MANIFEST_PATH="$ARTIFACT_DIR/screenshot-manifest.json"
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
export CORTEX_DASHBOARD_TEST_URL="${CORTEX_DASHBOARD_TEST_URL:-http://127.0.0.1:8792}"
export CORTEX_CONFIG_PATH="$PROJECT_ROOT/config/default-providers.json"

echo "[temp dir: $CORTEX_DATA_DIR]"
echo "[artifacts: $ARTIFACT_DIR]"

rm -rf "$ARTIFACT_DIR"
mkdir -p "$ARTIFACT_DIR"

cleanup() {
  if [[ -n "${SERVER_PID:-}" ]]; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT

echo "--- ensure playwright chromium ---"
cd "$PROJECT_ROOT/apps/web"
if ! npx playwright install --dry-run chromium 2>/dev/null | grep -q "chromium"; then
  npx playwright install chromium
fi

echo "--- build dashboard ---"
cd "$PROJECT_ROOT"
cargo build --release --bin cortex >/dev/null 2>&1
cd "$PROJECT_ROOT/apps/web"
npm run build >/dev/null 2>&1

echo "--- start dashboard ---"
cd "$PROJECT_ROOT"
"$PROJECT_ROOT/target/release/cortex" dashboard serve --host 127.0.0.1 --port 8792 >/dev/null 2>&1 &
SERVER_PID=$!

for _ in $(seq 1 20); do
  if curl -sf "$CORTEX_DASHBOARD_TEST_URL/" >/dev/null 2>&1; then
    break
  fi
  sleep 1
done

if ! curl -sf "$CORTEX_DASHBOARD_TEST_URL/" >/dev/null 2>&1; then
  echo "ERROR: dashboard server failed to return HTTP 200 at $CORTEX_DASHBOARD_TEST_URL"
  exit 1
fi

echo "--- capture section screenshots ---"
cd "$PROJECT_ROOT/apps/web"
if ! npx playwright test e2e/screenshot-overview.spec.ts --config playwright.config.ts --project=chromium; then
  echo "ERROR: screenshot helper failed"
  exit 1
fi

if [[ ! -f "$MANIFEST_PATH" ]]; then
  echo "ERROR: missing screenshot manifest at $MANIFEST_PATH"
  exit 1
fi

echo "--- verify manifest and screenshot files ---"
python3 - "$PROJECT_ROOT" "$MANIFEST_PATH" <<'PY'
import json
import os
import pathlib
import sys

project_root = pathlib.Path(sys.argv[1])
manifest_path = pathlib.Path(sys.argv[2])
manifest = json.loads(manifest_path.read_text())
shots = manifest.get("screenshots", [])
if len(shots) != 7:
    raise SystemExit(f"expected 7 screenshots in manifest, found {len(shots)}")
for shot in shots:
    path = project_root / shot["path"]
    if not path.is_file():
        raise SystemExit(f"missing screenshot listed in manifest: {path}")
    if path.stat().st_size <= 0:
        raise SystemExit(f"empty screenshot listed in manifest: {path}")
print("manifest verified")
PY

echo "--- screenshot outputs ---"
find "$ARTIFACT_DIR" -maxdepth 1 -type f \( -name '*.png' -o -name 'screenshot-manifest.json' \) -print | sort
echo "=== UI screenshots captured successfully ==="
