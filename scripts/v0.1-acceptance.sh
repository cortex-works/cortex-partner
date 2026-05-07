#!/usr/bin/env bash
# v0.1 Unified Acceptance Runner
# Safe. No provider calls unless explicitly enabled.

set -euo pipefail

PASS_SUITES=0
FAIL_SUITES=0
SKIP_SUITES=0
FAILED_SUITE_NAMES=""

run_suite() {
  local name="$1" script="$2" env_override="${3:-}"
  echo ""
  echo "===== $name ====="
  if env $env_override bash "$script"; then
    echo "===== $name: PASS ====="
    PASS_SUITES=$((PASS_SUITES+1))
  else
    echo "===== $name: FAIL ====="
    FAIL_SUITES=$((FAIL_SUITES+1))
    FAILED_SUITE_NAMES="$FAILED_SUITE_NAMES $name"
  fi
}

run_skippable() {
  local name="$1" script="$2"
  echo ""
  echo "===== $name ====="
  bash "$script"
  local rc=$?
  if [ $rc -eq 0 ]; then
    echo "===== $name: PASS ====="
    PASS_SUITES=$((PASS_SUITES+1))
  elif [ $rc -eq 254 ] || [ $rc -eq 255 ]; then
    echo "===== $name: SKIP ====="
    SKIP_SUITES=$((SKIP_SUITES+1))
  else
    echo "===== $name: FAIL ====="
    FAIL_SUITES=$((FAIL_SUITES+1))
    FAILED_SUITE_NAMES="$FAILED_SUITE_NAMES $name"
  fi
}

echo "========================================="
echo "  v0.1 Local Alpha Acceptance Runner"
echo "========================================="

# Always-run safe suites
run_suite "CLI Acceptance"   ./scripts/v0.1-cli-acceptance.sh ""
run_suite "MCP Acceptance"   ./scripts/v0.1-mcp-acceptance.sh ""
run_suite "Archive Acceptance" ./scripts/v0.1-archive-acceptance.sh ""

# Optional browser suite
if [[ "${CORTEX_ENABLE_V01_FULL_ACCEPTANCE:-}" == "true" ]]; then
  run_suite "Browser Acceptance" ./scripts/v0.1-browser-acceptance.sh "CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true"
else
  if [[ "${CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE:-}" == "true" ]]; then
    run_suite "Browser Acceptance" ./scripts/v0.1-browser-acceptance.sh "CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true"
  else
    echo ""
    echo "===== Browser Acceptance: SKIP ====="
    echo "(set CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true)"
    SKIP_SUITES=$((SKIP_SUITES+1))
  fi
fi

# Summary
echo ""
echo "========================================="
echo "  v0.1 Acceptance: $PASS_SUITES passed, $FAIL_SUITES failed, $SKIP_SUITES skipped"
echo "========================================="

if [ "$FAIL_SUITES" -gt 0 ]; then
  echo "FAILED suites:$FAILED_SUITE_NAMES"
  exit 1
fi

echo "All acceptance suites passed."
