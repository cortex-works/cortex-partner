#!/usr/bin/env bash
# Final Release Proof Runner
set -euo pipefail

if [[ "${CORTEX_RELEASE_MODE:-false}" != "true" && "${CORTEX_FINAL_RELEASE_STRICT:-false}" != "true" ]]; then
  echo "This is a release-mode script. For normal review use scripts/package-code-review-bundle.sh" >&2
  echo "Set CORTEX_RELEASE_MODE=true or CORTEX_FINAL_RELEASE_STRICT=true to run release proof." >&2
  exit 1
fi

if [[ "${CORTEX_STRICT_PROOF_APPROVED:-false}" != "true" ]]; then
  echo "ERROR: CORTEX_STRICT_PROOF_APPROVED is not set to true." >&2
  echo "Strict release proof cannot run without explicit approval." >&2
  echo "Set CORTEX_STRICT_PROOF_APPROVED=true to proceed." >&2
  echo "This guard prevents accidental strict proof execution in normal mode." >&2
  exit 1
fi

PASS_SUITES=0
FAIL_SUITES=0
SKIP_SUITES=0
FAILED=""
RESULT_ROWS=()

record_result() {
  local name="$1" status="$2" detail="${3:-}"
  RESULT_ROWS+=("$name|$status|$detail")
  case "$status" in
    PASS) PASS_SUITES=$((PASS_SUITES+1)) ;;
    FAIL)
      FAIL_SUITES=$((FAIL_SUITES+1))
      FAILED="$FAILED $name"
      ;;
    SKIP) SKIP_SUITES=$((SKIP_SUITES+1)) ;;
  esac
}

run_check() {
  local name="$1"; shift
  echo ""
  echo "===== $name ====="
  if ( eval "$@" ) >/dev/null 2>&1; then
    echo "===== $name: PASS ====="
    record_result "$name" "PASS"
  else
    echo "===== $name: FAIL ====="
    record_result "$name" "FAIL"
  fi
}

run_script() {
  local name="$1" script="$2"
  echo ""
  echo "===== $name ====="
  if bash "$script" >/dev/null 2>&1; then
    echo "===== $name: PASS ====="
    record_result "$name" "PASS"
  else
    echo "===== $name: FAIL ====="
    record_result "$name" "FAIL"
  fi
}

run_check_safe() {
  local name="$1"; shift
  echo ""
  echo "===== $name ====="
  if (
    env \
      -u CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD \
      -u CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD \
      -u CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF \
      -u CORTEX_ENABLE_REAL_PROVIDERS \
      -u CORTEX_ENABLE_REAL_EXECUTION \
      bash -lc "$*"
  ) >/dev/null 2>&1; then
    echo "===== $name: PASS ====="
    record_result "$name" "PASS"
  else
    echo "===== $name: FAIL ====="
    record_result "$name" "FAIL"
  fi
}

run_script_safe() {
  local name="$1" script="$2"
  echo ""
  echo "===== $name ====="
  if env \
      -u CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD \
      -u CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD \
      -u CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF \
      -u CORTEX_ENABLE_REAL_PROVIDERS \
      -u CORTEX_ENABLE_REAL_EXECUTION \
      bash "$script" >/dev/null 2>&1; then
    echo "===== $name: PASS ====="
    record_result "$name" "PASS"
  else
    echo "===== $name: FAIL ====="
    record_result "$name" "FAIL"
  fi
}

skip_check() {
  local name="$1" detail="${2:-optional}"
  echo ""
  echo "===== $name: SKIP ====="
  record_result "$name" "SKIP" "$detail"
}

print_summary() {
  echo ""
  echo "-----------------------------------------"
  printf '%-28s %s\n' "Suite" "Result"
  echo "-----------------------------------------"
  local row name status detail
  for row in "${RESULT_ROWS[@]}"; do
    IFS='|' read -r name status detail <<<"$row"
    if [[ -n "$detail" ]]; then
      printf '%-28s %s (%s)\n' "$name" "$status" "$detail"
    else
      printf '%-28s %s\n' "$name" "$status"
    fi
  done
  echo "-----------------------------------------"
}

echo "========================================="
echo "  Final Release Proof"
echo "========================================="

PROOF_RUN_STARTED_AT="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
export CORTEX_PROOF_RUN_STARTED_AT="$PROOF_RUN_STARTED_AT"
PHASE_NAME="${PHASE_NAME:-phase1.70}"

run_check "Rust Format"   "cargo fmt --all -- --check"
run_check "Clippy" "cargo clippy --all-targets --all-features -- -D warnings"
run_check "Rust Tests"   "cargo test --all"
run_check "Frontend Check" "cd apps/web && npm run check"

run_script "Static Regression" "./scripts/browser-ui-static-regression.sh"
run_script "Core Readiness" "./scripts/core-release-readiness.sh"
run_script "Partner Workflow Proof" "./scripts/partner-workflow-proof.sh"
run_script "Token Optimization Proof" "./scripts/token-optimization-proof.sh"
run_script "MCP Dynamic Tools Proof" "./scripts/mcp-dynamic-tools-proof.sh"
run_script "Provider Parity Proof" "./scripts/provider-parity-proof.sh"
run_script "Provider Tool Parity" "./scripts/provider-tool-parity-smoke.sh"
run_script "Model Parity Smoke" "./scripts/model-parity-smoke.sh"
run_script_safe "Live Provider Dogfood" "./scripts/live-provider-dogfood.sh"
run_script_safe "Live Partner Workflow Dogfood" "./scripts/live-partner-workflow-dogfood.sh"
run_script_safe "Native Loop Live Proof" "./scripts/native-loop-live-proof.sh"
run_script_safe "Provider Loop Matrix" "./scripts/provider-loop-matrix-proof.sh"
run_script "Dynamic Tools Smoke" "./scripts/dynamic-tools-smoke.sh"

# Optional: browser acceptance
if [[ "${CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE:-}" == "true" ]] || [[ "${CORTEX_FINAL_RELEASE_STRICT:-}" == "true" ]]; then
  run_check "Browser Acceptance" "CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true ./scripts/v0.1-browser-acceptance.sh"
else
  skip_check "Browser Acceptance" "set CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true to run"
fi

# Strict mode: screenshots must be regenerated for this run
if [[ "${CORTEX_FINAL_RELEASE_STRICT:-}" == "true" ]]; then
  run_check_safe "Safe Dogfood Logs" "PHASE_NAME=$PHASE_NAME ./scripts/generate-phase-dogfood-logs.sh"
  run_check "UI Screenshots" "CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh"
  run_check "Review Artifact" "PHASE_NAME=$PHASE_NAME ./scripts/package-review-artifacts.sh"
elif [[ "${CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW:-}" == "true" ]]; then
  run_check_safe "Safe Dogfood Logs" "PHASE_NAME=$PHASE_NAME ./scripts/generate-phase-dogfood-logs.sh"
  run_check "UI Screenshots" "CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh"
  run_check "Review Artifact" "PHASE_NAME=$PHASE_NAME ./scripts/package-review-artifacts.sh"
else
  skip_check "UI Screenshots" "set CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true"
  skip_check "Review Artifact" "requires fresh screenshots"
fi

print_summary

echo ""
echo "========================================="
echo "  Final Proof: $PASS_SUITES passed, $FAIL_SUITES failed, $SKIP_SUITES skipped"
echo "========================================="
if [ "$FAIL_SUITES" -gt 0 ]; then echo "FAILED:$FAILED"; exit 1; fi
echo "All release proofs pass."
