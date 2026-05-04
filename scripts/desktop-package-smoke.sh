#!/usr/bin/env bash
set -euo pipefail

if [[ "${CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE:-false}" != "true" ]]; then
    echo "SKIP: desktop package smoke disabled"
    exit 0
fi

echo "=== Desktop Packaging Smoke Test ==="

APP_DIR="$(pwd)/apps/desktop"
if [[ ! -d "$APP_DIR" ]]; then
    echo "FAIL: desktop app directory missing: $APP_DIR"
    exit 1
fi

if [[ ! -d "$APP_DIR/node_modules" ]]; then
    if [[ "${CORTEX_DESKTOP_SMOKE_INSTALL:-false}" == "true" ]]; then
        echo "-- npm ci"
        npm --prefix "$APP_DIR" ci --no-audit --no-fund
    else
        echo "FAIL: node_modules missing for desktop package smoke"
        echo "Set CORTEX_DESKTOP_SMOKE_INSTALL=true to allow npm ci, or run: npm --prefix $APP_DIR ci"
        exit 1
    fi
fi

echo "-- npm typecheck"
npm --prefix "$APP_DIR" run --silent typecheck

echo "-- npm build"
npm --prefix "$APP_DIR" run --silent build

if [[ "${CORTEX_DESKTOP_PACKAGE_BUILD:-false}" == "true" ]]; then
    echo "-- npm run tauri:build"
    npm --prefix "$APP_DIR" run --silent tauri:build
else
    echo "SKIP: desktop package build disabled (set CORTEX_DESKTOP_PACKAGE_BUILD=true to enable npm run tauri:build)"
fi

echo "=== Desktop package smoke test passed ==="
