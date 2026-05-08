#!/usr/bin/env bash
# Final Release Proof Runner — Repaired
# Handles both shell commands and script paths correctly.
set -euo pipefail

PASS_SUITES=0; FAIL_SUITES=0; FAILED=""

run_check() {
  local name="$1"; shift
  echo ""; echo "===== $name ====="
  if ( eval "$@" ) >/dev/null 2>&1; then
    echo "===== $name: PASS ====="; PASS_SUITES=$((PASS_SUITES+1))
  else
    echo "===== $name: FAIL ====="; FAIL_SUITES=$((FAIL_SUITES+1)); FAILED="$FAILED $name"
  fi
}

run_script() {
  local name="$1" script="$2"
  echo ""; echo "===== $name ====="
  if bash "$script" >/dev/null 2>&1; then
    echo "===== $name: PASS ====="; PASS_SUITES=$((PASS_SUITES+1))
  else
    echo "===== $name: FAIL ====="; FAIL_SUITES=$((FAIL_SUITES+1)); FAILED="$FAILED $name"
  fi
}

echo "========================================="
echo "  Final Release Proof (Repaired)"
echo "========================================="

PROOF_RUN_STARTED_AT="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
export CORTEX_PROOF_RUN_STARTED_AT="$PROOF_RUN_STARTED_AT"

run_check "Rust Format"   "cargo fmt --all -- --check"
run_check "Rust Tests"   "cargo test --all"
run_check "Frontend Check" "cd apps/web && npm run check"

run_script "Static Regression" "./scripts/browser-ui-static-regression.sh"
run_script "Core Readiness" "./scripts/core-release-readiness.sh"
run_script "Partner Workflow Proof" "./scripts/partner-workflow-proof.sh"
run_script "Token Optimization Proof" "./scripts/token-optimization-proof.sh"
run_script "MCP Dynamic Tools Proof" "./scripts/mcp-dynamic-tools-proof.sh"
run_script "Provider Parity Proof" "./scripts/provider-parity-proof.sh"
run_script "Dynamic Tools Smoke" "./scripts/dynamic-tools-smoke.sh"

# Optional: browser acceptance
if [[ "${CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE:-}" == "true" ]] || [[ "${CORTEX_FINAL_RELEASE_STRICT:-}" == "true" ]]; then
  run_check "Browser Acceptance" "CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true ./scripts/v0.1-browser-acceptance.sh"
elif [[ "${CORTEX_FINAL_RELEASE_STRICT:-}" == "true" ]]; then
  echo ""; echo "===== Browser Acceptance: FAIL (required in strict mode) ====="; FAIL_SUITES=$((FAIL_SUITES+1)); FAILED="$FAILED browser_acceptance"
else
  echo ""; echo "===== Browser Acceptance: SKIP ====="
fi

# Strict mode: screenshots must be regenerated for this run
if [[ "${CORTEX_FINAL_RELEASE_STRICT:-}" == "true" ]]; then
  run_check "UI Screenshots" "CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh"
  run_check "Review Artifact" "PHASE_NAME=${PHASE_NAME:-phase1.64} ./scripts/package-review-artifacts.sh"
elif [[ "${CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW:-}" == "true" ]]; then
  run_check "UI Screenshots" "CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh"
  run_check "Review Artifact" "PHASE_NAME=${PHASE_NAME:-phase1.64} ./scripts/package-review-artifacts.sh"
else
  echo ""; echo "===== UI Screenshots: SKIP ====="
  echo ""; echo "===== Review Artifact: SKIP ====="
fi

echo ""
echo "========================================="
echo "  Final Proof: $PASS_SUITES passed, $FAIL_SUITES failed"
echo "========================================="
if [ "$FAIL_SUITES" -gt 0 ]; then echo "FAILED:$FAILED"; exit 1; fi
echo "All release proofs pass."
