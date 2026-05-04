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
    if [[ "${CORTEX_DESKTOP_SMOKE_INSTALL:-false}" == "true" ]]; then
        echo "-- npm ci"
        npm --prefix "$APP_DIR" ci
    else
        echo "FAIL: node_modules missing for desktop smoke"
        echo "Set CORTEX_DESKTOP_SMOKE_INSTALL=true to allow npm ci, or run: npm --prefix $APP_DIR ci"
        exit 1
    fi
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
