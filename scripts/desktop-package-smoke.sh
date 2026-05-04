#!/usr/bin/env bash
set -Eeuo pipefail

trap 'echo "FAIL: desktop package smoke failed at line $LINENO"' ERR

if [[ "${CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE:-false}" != "true" ]]; then
    echo "SKIP: desktop package smoke disabled"
    exit 0
fi

echo "=== Desktop Packaging Smoke Test ==="

START_TS="$(date +%s)"

echo "mode: package_smoke=${CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE:-false} package_build=${CORTEX_DESKTOP_PACKAGE_BUILD:-false} allow_install=${CORTEX_DESKTOP_SMOKE_INSTALL:-false}"

APP_DIR="$(pwd)/apps/desktop"
if [[ ! -d "$APP_DIR" ]]; then
    echo "FAIL: desktop app directory missing: $APP_DIR"
    exit 1
fi

run_step() {
    local label="$1"
    shift
    local step_start
    step_start="$(date +%s)"
    echo "-- $label"
    "$@"
    local step_elapsed
    step_elapsed="$(( $(date +%s) - step_start ))"
    echo "PASS: $label (${step_elapsed}s)"
}

if [[ ! -d "$APP_DIR/node_modules" ]]; then
    if [[ "${CORTEX_DESKTOP_SMOKE_INSTALL:-false}" == "true" ]]; then
        run_step "npm ci" npm --prefix "$APP_DIR" ci --no-audit --no-fund
    else
        echo "FAIL: node_modules missing for desktop package smoke"
        echo "Set CORTEX_DESKTOP_SMOKE_INSTALL=true to allow npm ci, or run: npm --prefix $APP_DIR ci"
        exit 1
    fi
fi

run_step "npm typecheck" npm --prefix "$APP_DIR" run --silent typecheck

run_step "npm build" npm --prefix "$APP_DIR" run --silent build

report_artifacts() {
    local bundle_dir="$1"
    local max_lines=30
    local count=0
    if [[ ! -d "$bundle_dir" ]]; then
        return 1
    fi

    while IFS= read -r file; do
        local size_bytes
        size_bytes="$(wc -c < "$file" | tr -d ' ')"
        echo "artifact: $file (${size_bytes} bytes)"
        count=$((count + 1))
        if [[ $count -ge $max_lines ]]; then
            echo "info: artifact output capped at ${max_lines} lines"
            break
        fi
    done < <(find "$bundle_dir" -type f -print | LC_ALL=C sort)

    [[ $count -gt 0 ]]
}

if [[ "${CORTEX_DESKTOP_PACKAGE_BUILD:-false}" == "true" ]]; then
    run_step "npm run tauri:build" npm --prefix "$APP_DIR" run --silent tauri:build
    BUNDLE_DIR="$APP_DIR/src-tauri/target/release/bundle"
    if report_artifacts "$BUNDLE_DIR"; then
        if [[ "${CORTEX_DESKTOP_PACKAGE_CHECKSUMS:-false}" == "true" ]]; then
            run_step "artifact checksums" "$(pwd)/scripts/checksum-artifacts.sh" "$BUNDLE_DIR"
        fi
    else
        if [[ "${CORTEX_DESKTOP_PACKAGE_REQUIRE_ARTIFACTS:-false}" == "true" ]]; then
            echo "FAIL: package build completed but no artifacts found in $BUNDLE_DIR"
            exit 1
        fi
        echo "WARN: package build completed but no artifacts found in $BUNDLE_DIR"
    fi
else
    echo "SKIP: desktop package build disabled (set CORTEX_DESKTOP_PACKAGE_BUILD=true to enable npm run tauri:build)"
fi

TOTAL_ELAPSED="$(( $(date +%s) - START_TS ))"
echo "elapsed: ${TOTAL_ELAPSED}s"
echo "=== Desktop package smoke test passed ==="
