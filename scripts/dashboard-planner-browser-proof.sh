#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
WEB_DIR="$ROOT/apps/web"

usage() {
  cat <<'EOF'
Usage: ./scripts/dashboard-planner-browser-proof.sh [--headed] [--debug]

Runs the cheap normal-mode Playwright proof for the Partner Planner Readiness panel.
It runs only apps/web/e2e/planner-readiness.spec.ts through:
  cd apps/web && npm run e2e:v01 -- planner-readiness

This script does not create screenshots, release artifacts, or full source archives,
and it does not require live provider keys.

Options:
  --headed   Run the planner proof in headed mode for local debugging.
  --debug    Run the planner proof with Playwright debug mode.
EOF
}

PLAYWRIGHT_ARGS=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --help)
      usage
      exit 0
      ;;
    --headed)
      PLAYWRIGHT_ARGS+=("--headed")
      ;;
    --debug)
      PLAYWRIGHT_ARGS+=("--debug")
      ;;
    *)
      echo "unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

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

MONITORED_ARTIFACT_DIRS=(
  "$WEB_DIR/test-results"
  "$WEB_DIR/playwright-report"
  "$ROOT/artifacts/ui-overview"
)

IGNORED_MONITORED_FILES=(
  ".last-run.json"
)

find_monitored_files() {
  local dir="$1"
  [[ -d "$dir" ]] || return 0

  local prune_args=()
  for ignored in "${IGNORED_MONITORED_FILES[@]}"; do
    prune_args+=( ! -name "$ignored" )
  done

  find "$dir" -type f "${prune_args[@]}"
}

count_monitored_files() {
  local dir="$1"
  if [[ -d "$dir" ]]; then
    find_monitored_files "$dir" | wc -l | tr -d ' '
  else
    printf '0'
  fi
}

print_monitored_counts() {
  local label="$1"
  echo "$label"
  for dir in "${MONITORED_ARTIFACT_DIRS[@]}"; do
    echo "  $(count_monitored_files "$dir") file(s): $dir"
  done
}

file_signature() {
  local file="$1"
  if stat -f '%N|%z|%m' "$file" >/dev/null 2>&1; then
    stat -f '%N|%z|%m' "$file"
  elif stat -c '%n|%s|%Y' "$file" >/dev/null 2>&1; then
    stat -c '%n|%s|%Y' "$file"
  else
    python3 - "$file" <<'PY'
import os
import sys

path = sys.argv[1]
st = os.stat(path)
print(f"{path}|{st.st_size}|{int(st.st_mtime)}")
PY
  fi
}

snapshot_monitored_state() {
  for dir in "${MONITORED_ARTIFACT_DIRS[@]}"; do
    [[ -d "$dir" ]] || continue
    find_monitored_files "$dir" | while IFS= read -r file; do
      [[ -n "$file" ]] || continue
      file_signature "$file"
    done
  done | sort
}

snapshot_matching_files() {
  local pattern="$1"
  shift
  for dir in "$@"; do
    [[ -d "$dir" ]] || continue
    find "$dir" -type f -name "$pattern" -print
  done | sort
}

print_snapshot_diff() {
  local before="$1"
  local after="$2"
  diff -u <(printf '%s\n' "$before") <(printf '%s\n' "$after") || true
}

BEFORE_RELEASE_ARTIFACTS="$(snapshot_release_artifacts)"
BEFORE_MONITORED_STATE="$(snapshot_monitored_state)"
BEFORE_SCREENSHOTS="$(snapshot_matching_files '*.png' "${MONITORED_ARTIFACT_DIRS[@]}")"
BEFORE_VIDEOS="$(snapshot_matching_files '*.webm' "$WEB_DIR/test-results" "$WEB_DIR/playwright-report")"
BEFORE_TRACES="$(snapshot_matching_files '*.zip' "$WEB_DIR/test-results" "$WEB_DIR/playwright-report")"

echo "=== Dashboard Planner Browser Proof ==="
echo "Mode: normal"
echo "Spec: apps/web/e2e/planner-readiness.spec.ts"
echo "Screenshots: off"
echo "Video: off"
echo "Trace: off on passing runs"
echo "Live providers: disabled"
if [[ ${#PLAYWRIGHT_ARGS[@]} -gt 0 ]]; then
  echo "Extra Playwright args: ${PLAYWRIGHT_ARGS[*]}"
fi
print_monitored_counts "Artifact counts before run:"

cd "$WEB_DIR"
npm run e2e:v01 -- "${PLAYWRIGHT_ARGS[@]}" planner-readiness

AFTER_MONITORED_STATE="$(snapshot_monitored_state)"
AFTER_SCREENSHOTS="$(snapshot_matching_files '*.png' "${MONITORED_ARTIFACT_DIRS[@]}")"
AFTER_VIDEOS="$(snapshot_matching_files '*.webm' "$WEB_DIR/test-results" "$WEB_DIR/playwright-report")"
AFTER_TRACES="$(snapshot_matching_files '*.zip' "$WEB_DIR/test-results" "$WEB_DIR/playwright-report")"
print_monitored_counts "Artifact counts after run:"

if [[ "$(snapshot_release_artifacts)" != "$BEFORE_RELEASE_ARTIFACTS" ]]; then
  echo "FAIL: release artifacts changed during planner browser proof" >&2
  exit 1
fi

if [[ "$BEFORE_SCREENSHOTS" != "$AFTER_SCREENSHOTS" ]]; then
  echo "FAIL: screenshot artifacts changed during planner browser proof" >&2
  print_snapshot_diff "$BEFORE_SCREENSHOTS" "$AFTER_SCREENSHOTS" >&2
  exit 1
fi

if [[ "$BEFORE_VIDEOS" != "$AFTER_VIDEOS" ]]; then
  echo "FAIL: video artifacts changed during planner browser proof" >&2
  print_snapshot_diff "$BEFORE_VIDEOS" "$AFTER_VIDEOS" >&2
  exit 1
fi

if [[ "$BEFORE_TRACES" != "$AFTER_TRACES" ]]; then
  echo "FAIL: trace zip artifacts changed during planner browser proof" >&2
  print_snapshot_diff "$BEFORE_TRACES" "$AFTER_TRACES" >&2
  exit 1
fi

if [[ "$BEFORE_MONITORED_STATE" != "$AFTER_MONITORED_STATE" ]]; then
  echo "FAIL: monitored browser artifact files changed during planner browser proof" >&2
  print_snapshot_diff "$BEFORE_MONITORED_STATE" "$AFTER_MONITORED_STATE" >&2
  exit 1
fi

echo "dashboard_planner_browser_artifacts: PASS"

echo "dashboard_planner_browser_proof: PASS"