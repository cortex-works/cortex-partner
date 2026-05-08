#!/usr/bin/env bash
# Final Release Proof Runner
set -euo pipefail
PASS_SUITES=0; FAIL_SUITES=0; FAILED=""
run_proof() {
  local name="$1" script="$2"
  echo ""; echo "===== $name ====="
  if bash "$script"; then echo "===== $name: PASS ====="; PASS_SUITES=$((PASS_SUITES+1))
  else echo "===== $name: FAIL ====="; FAIL_SUITES=$((FAIL_SUITES+1)); FAILED="$FAILED $name"; fi
}
echo "========================================="
echo "  Final Release Proof"
echo "========================================="

run_proof "Rust Format" "cargo fmt --all -- --check"
run_proof "Rust Clippy" "cargo clippy --all-targets --all-features -- -D warnings"
run_proof "Rust Tests" "cargo test --all"
run_proof "Frontend Check" "cd apps/web && npm run check"
run_proof "Static Regression" "./scripts/browser-ui-static-regression.sh"
run_proof "Core Readiness" "./scripts/core-release-readiness.sh"
run_proof "Partner Workflow" "./scripts/partner-workflow-proof.sh"
run_proof "Token Optimization" "./scripts/token-optimization-proof.sh"
run_proof "MCP Dynamic Tools" "./scripts/mcp-dynamic-tools-proof.sh"
run_proof "Provider Parity" "./scripts/provider-parity-proof.sh"
run_proof "Dynamic Tools Smoke" "./scripts/dynamic-tools-smoke.sh"

echo ""
echo "========================================="
echo "  Final Proof: $PASS_SUITES passed, $FAIL_SUITES failed"
echo "========================================="
if [ "$FAIL_SUITES" -gt 0 ]; then echo "FAILED:$FAILED"; exit 1; fi
echo "All release proofs pass."
