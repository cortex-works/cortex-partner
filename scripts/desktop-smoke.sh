#!/usr/bin/env bash
set -euo pipefail

if [[ "${CORTEX_ENABLE_DESKTOP_SMOKE:-false}" != "true" ]]; then
    echo "SKIP: desktop smoke disabled"
    exit 0
fi

echo "=== Desktop Setup Wizard Smoke Test ==="

APP_DIR="$(pwd)/apps/desktop"
if [[ ! -d "$APP_DIR" ]]; then
    echo "FAIL: desktop app directory missing: $APP_DIR"
    exit 1
fi

if [[ ! -d "$APP_DIR/node_modules" ]]; then
    echo "-- npm install"
    npm --prefix "$APP_DIR" install
fi

echo "-- npm typecheck"
npm --prefix "$APP_DIR" run typecheck

echo "-- npm build"
npm --prefix "$APP_DIR" run build

if command -v tauri >/dev/null 2>&1; then
    echo "-- tauri info"
tauri info || true
elif [[ -x "$APP_DIR/node_modules/.bin/tauri" ]]; then
    echo "-- tauri info (local)"
    "$APP_DIR/node_modules/.bin/tauri" info || true
else
    echo "WARN: tauri CLI not found; skipping tauri info"
fi

echo "=== Desktop smoke test passed ==="
