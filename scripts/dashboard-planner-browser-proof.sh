#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
WEB_DIR="$ROOT/apps/web"

usage() {
  cat <<'EOF'
Usage: ./scripts/dashboard-planner-browser-proof.sh [--headed] [--debug] [--self-test]

Runs the cheap normal-mode Playwright proof for the Partner Planner Readiness panel.
It runs only apps/web/e2e/planner-readiness.spec.ts through:
  cd apps/web && npm run e2e:v01 -- planner-readiness

This script does not create screenshots, release artifacts, or full source archives,
and it does not require live provider keys.

Options:
  --headed   Run the planner proof in headed mode for local debugging.
  --debug    Run the planner proof with Playwright debug mode.
  --self-test  Exercise the artifact guard helpers without running Playwright.
EOF
}

PLAYWRIGHT_ARGS=()
SELF_TEST=false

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
    --self-test)
      SELF_TEST=true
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

if [[ "$SELF_TEST" != true ]]; then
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

run_guard_self_test() {
  local tmp_root
  tmp_root="$(mktemp -d)"
  trap 'rm -rf "$tmp_root"' RETURN

  local -a MONITORED_ARTIFACT_DIRS=(
    "$tmp_root/test-results"
    "$tmp_root/playwright-report"
    "$tmp_root/ui-overview"
  )

  mkdir -p "${MONITORED_ARTIFACT_DIRS[@]}"
  printf '{"status":"ok"}\n' > "$tmp_root/test-results/.last-run.json"
  printf 'example\n' > "$tmp_root/test-results/example.txt"
  printf '<html>report</html>\n' > "$tmp_root/playwright-report/report.html"
  printf 'png\n' > "$tmp_root/test-results/capture.png"
  printf 'webm\n' > "$tmp_root/playwright-report/run.webm"
  printf 'zip\n' > "$tmp_root/test-results/trace.zip"

  local signature
  signature="$(file_signature "$tmp_root/test-results/example.txt")"
  [[ -n "$signature" ]] || {
    echo "FAIL: file_signature returned empty output" >&2
    exit 1
  }

  local snapshot_before
  snapshot_before="$(snapshot_monitored_state)"
  [[ "$snapshot_before" == *"example.txt"* ]] || {
    echo "FAIL: snapshot did not include example.txt" >&2
    exit 1
  }
  [[ "$snapshot_before" != *".last-run.json"* ]] || {
    echo "FAIL: snapshot included ignored .last-run.json" >&2
    exit 1
  }

  local screenshots videos traces
  screenshots="$(snapshot_matching_files '*.png' "${MONITORED_ARTIFACT_DIRS[@]}")"
  videos="$(snapshot_matching_files '*.webm' "$tmp_root/test-results" "$tmp_root/playwright-report")"
  traces="$(snapshot_matching_files '*.zip' "$tmp_root/test-results" "$tmp_root/playwright-report")"

  [[ "$screenshots" == *"capture.png"* ]] || {
    echo "FAIL: screenshot matching did not detect capture.png" >&2
    exit 1
  }
  [[ "$videos" == *"run.webm"* ]] || {
    echo "FAIL: video matching did not detect run.webm" >&2
    exit 1
  }
  [[ "$traces" == *"trace.zip"* ]] || {
    echo "FAIL: trace matching did not detect trace.zip" >&2
    exit 1
  }

  printf 'changed\n' >> "$tmp_root/test-results/example.txt"
  local snapshot_after
  snapshot_after="$(snapshot_monitored_state)"
  [[ "$snapshot_before" != "$snapshot_after" ]] || {
    echo "FAIL: snapshot diff did not detect the changed file" >&2
    exit 1
  }

  if diff -u <(printf '%s\n' "$snapshot_before") <(printf '%s\n' "$snapshot_after") >/dev/null; then
    echo "FAIL: diff output did not detect the changed snapshot" >&2
    exit 1
  fi

  echo "dashboard_planner_browser_guard_self_test: PASS"
}

if [[ "$SELF_TEST" == true ]]; then
  run_guard_self_test
  exit 0
fi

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