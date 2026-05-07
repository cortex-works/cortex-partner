#!/usr/bin/env bash
# Real Situation Workflow Acceptance — Unified Runner

set -euo pipefail

PASS_SUITES=0; FAIL_SUITES=0; SKIP_SUITES=0
FAILED_NAMES=""

run_suite() {
  local name="$1" script="$2"
  echo ""; echo "===== $name ====="
  local rc=0
  bash "$script" || rc=$?
  if [ $rc -eq 0 ]; then
    echo "===== $name: PASS ====="; PASS_SUITES=$((PASS_SUITES+1))
  else
    echo "===== $name: FAIL ====="; FAIL_SUITES=$((FAIL_SUITES+1))
    FAILED_NAMES="$FAILED_NAMES $name"
  fi
}

run_skippable() {
  local name="$1" script="$2"
  echo ""; echo "===== $name ====="
  local rc=0
  bash "$script" || rc=$?
  if [ $rc -eq 0 ]; then PASS_SUITES=$((PASS_SUITES+1)); echo "===== $name: PASS ====="
  elif [ $rc -eq 1 ]; then FAIL_SUITES=$((FAIL_SUITES+1)); FAILED_NAMES="$FAILED_NAMES $name"; echo "===== $name: FAIL ====="
  else SKIP_SUITES=$((SKIP_SUITES+1)); echo "===== $name: SKIP ====="
  fi
}

echo "========================================="
echo "  Real Situation Workflow Acceptance"
echo "========================================="

# Always-run safe suites
run_suite "MCP Workflow"         ./scripts/real-workflow-mcp.sh
run_suite "Partner Workflow"     ./scripts/real-workflow-partner.sh
run_suite "v0.1 Archive Accept"  ./scripts/v0.1-archive-acceptance.sh

# Browser
if [[ "${CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE:-}" == "true" ]]; then
  run_suite "Browser Workflow" ./scripts/v0.1-browser-acceptance.sh
else
  SKIP_SUITES=$((SKIP_SUITES+1))
  echo ""; echo "===== Browser Workflow: SKIP ====="
  echo "(set CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true)"
fi

# Provider (gated)
if [[ "${CORTEX_ENABLE_REAL_WORKFLOW_PROVIDER:-}" == "true" ]]; then
  run_suite "Provider Workflow" ./scripts/real-workflow-provider.sh
else
  SKIP_SUITES=$((SKIP_SUITES+1))
  echo ""; echo "===== Provider Workflow: SKIP ====="
  echo "(set CORTEX_ENABLE_REAL_WORKFLOW_PROVIDER=true)"
fi

echo ""
echo "========================================="
echo "  Real Workflow: $PASS_SUITES passed, $FAIL_SUITES failed, $SKIP_SUITES skipped"
echo "========================================="
if [ "$FAIL_SUITES" -gt 0 ]; then
  echo "FAILED:$FAILED_NAMES"; exit 1
fi
echo "All workflow suites passed."
