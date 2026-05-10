#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
WEB_DIR="$ROOT/apps/web"

usage() {
  cat <<'EOF'
Usage: ./scripts/dashboard-planner-browser-proof.sh

Runs the cheap normal-mode Playwright proof for the Partner Planner Readiness panel.
It runs only apps/web/e2e/planner-readiness.spec.ts through:
  cd apps/web && npm run e2e:v01 -- planner-readiness

This script does not create screenshots, release artifacts, or full source archives,
and it does not require live provider keys.
EOF
}

if [[ "${1:-}" == "--help" ]]; then
  usage
  exit 0
fi

if [[ $# -gt 0 ]]; then
  echo "unknown option: $1" >&2
  usage >&2
  exit 2
fi

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

if [[ ! -d "$WEB_DIR/node_modules" || ! -x "$WEB_DIR/node_modules/.bin/playwright" ]]; then
  echo "Playwright dependencies are not installed." >&2
  echo "Run: cd apps/web && npm install" >&2
  exit 2
fi

if ! (cd "$WEB_DIR" && node --input-type=commonjs <<'NODE'
const { chromium } = require("@playwright/test");
const fs = require("node:fs");
process.exit(fs.existsSync(chromium.executablePath()) ? 0 : 1);
NODE
); then
  echo "Playwright chromium is not installed." >&2
  echo "Run: cd apps/web && npx playwright install chromium" >&2
  exit 2
fi

snapshot_release_artifacts() {
  find "$ROOT" -maxdepth 1 -type f \( -name '*source.zip' -o -name '*review-artifacts*.zip' \) -print | sort
}

BEFORE_RELEASE_ARTIFACTS="$(snapshot_release_artifacts)"

echo "=== Dashboard Planner Browser Proof ==="
echo "Mode: normal"
echo "Spec: apps/web/e2e/planner-readiness.spec.ts"
echo "Screenshots: off"
echo "Live providers: disabled"

cd "$WEB_DIR"
npm run e2e:v01 -- planner-readiness

if [[ "$(snapshot_release_artifacts)" != "$BEFORE_RELEASE_ARTIFACTS" ]]; then
  echo "FAIL: release artifacts changed during planner browser proof" >&2
  exit 1
fi

echo "dashboard_planner_browser_proof: PASS"