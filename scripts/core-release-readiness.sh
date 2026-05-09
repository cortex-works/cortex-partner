#!/usr/bin/env bash
# Cortex Partner — Core Release Readiness Check
# Safe. No provider calls. No secrets.
set -euo pipefail
PASS=0; FAIL=0; SKIP=0; WARN=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
skip() { echo "  SKIP: $1"; SKIP=$((SKIP+1)); }
warn() { echo "  WARN: $1"; WARN=$((WARN+1)); }

run_required_check() {
  local label="$1"; shift
  if "$@" >/dev/null 2>&1; then
    pass "$label"
  else
    fail "$label"
  fi
}

run_required_script() {
  local label="$1" script="$2"
  if [ -f "$script" ]; then
    if bash "$script" >/dev/null 2>&1; then
      pass "$label"
    else
      fail "$label"
    fi
  else
    skip "$label (missing)"
  fi
}

echo "========================================="
echo "  Core Release Readiness Check"
echo "========================================="
echo ""

echo "--- Rust ---"
run_required_check "cargo check" cargo check --workspace
run_required_check "cargo fmt" cargo fmt --all -- --check
run_required_check "cargo test" cargo test --all

echo "--- Frontend ---"
run_required_check "typecheck" bash -lc "cd apps/web && npm run typecheck"
run_required_check "frontend tests" bash -lc "cd apps/web && npm run test"
run_required_check "build" bash -lc "cd apps/web && npm run build"

echo "--- Browser Static Regression ---"
run_required_script "static regression" "./scripts/browser-ui-static-regression.sh"

echo "--- CLI Smokes ---"
for s in cli-smoke mcp-smoke local-alpha-smoke; do
  f="scripts/${s}.sh"
  if [ -f "$f" ]; then
    if bash "$f" >/dev/null 2>&1; then pass "$s"; else fail "$s"; fi
  else skip "$s (missing)"; fi
done

echo "--- Dynamic Tools ---"
for s in dynamic-tools-smoke model-parity-smoke partner-optimization-smoke; do
  f="scripts/${s}.sh"
  if [ -f "$f" ]; then
    if bash "$f" >/dev/null 2>&1; then pass "$s"; else warn "$s"; fi
  else skip "$s (missing)"; fi
done

echo "--- Native Loop Proofs ---"
for s in provider-loop-matrix-proof live-partner-workflow-dogfood; do
  f="scripts/${s}.sh"
  if [ -f "$f" ]; then
    if bash "$f" >/dev/null 2>&1; then pass "$s"; else fail "$s"; fi
  else
    fail "$s (missing)"
  fi
done

echo "--- Partner Workflow ---"
if cargo run --bin cortex -- partner workflow --all --mock-tools --json >/dev/null 2>&1; then
  pass "partner workflow --all"
else
  fail "partner workflow --all"
fi

echo "--- Token Benchmark ---"
if TOK=$(cargo run --bin cortex -- partner benchmark-tokens --scenario repo_summary_large --use-tools --large --partner-workflow 2>&1); then
  if echo "$TOK" | grep -q "total reduction"; then
    pass "token benchmark"
  else
    fail "token benchmark output"
  fi
else
  fail "token benchmark"
fi

echo "--- Provider Parity ---"
if cargo run --bin cortex -- partner provider-parity --json >/dev/null 2>&1; then pass "provider parity"; else fail "provider parity"; fi
if bash ./scripts/provider-loop-matrix-proof.sh >/dev/null 2>&1; then pass "provider loop matrix"; else fail "provider loop matrix"; fi

echo "--- Security ---"
if git ls-files --error-unmatch .env >/dev/null 2>&1; then fail ".env tracked by git"; else pass ".env not tracked"; fi
if ARC=$(git archive --format=zip --output /tmp/chk.zip HEAD 2>/dev/null && unzip -l /tmp/chk.zip 2>/dev/null); then
  if echo "$ARC" | grep -qE "__MACOSX|\.DS_Store|\.env$"; then
    fail "archive has junk"
  else
    pass "archive clean"
  fi
else
  fail "archive clean"
fi
rm -f /tmp/chk.zip 2>/dev/null || true

echo ""
echo "========================================="
echo "  Readiness: $PASS passed, $FAIL failed, $WARN warned, $SKIP skipped"
echo "========================================="
if [ "$FAIL" -gt 0 ]; then
  echo "FAILURES: fix before release."
  exit 1
fi
echo "Ready for release."
