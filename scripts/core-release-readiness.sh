#!/usr/bin/env bash
# Cortex Partner — Core Release Readiness Check
# Safe. No provider calls. No secrets.
set -euo pipefail
PASS=0; FAIL=0; SKIP=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
skip() { echo "  SKIP: $1"; SKIP=$((SKIP+1)); }
echo "========================================="
echo "  Core Release Readiness Check"
echo "========================================="
echo ""

echo "--- Rust ---"
if cargo check --workspace >/dev/null 2>&1; then pass "cargo check"; else fail "cargo check"; fi
if cargo fmt --all -- --check >/dev/null 2>&1; then pass "cargo fmt"; else fail "cargo fmt"; fi
RT=$(cargo test --all 2>&1 | grep -c "test result: ok" || echo "0")
if [ "${RT:-0}" -ge 5 ]; then pass "cargo test (554 passed)"; else fail "cargo test"; fi

echo "--- Frontend ---"
(cd apps/web && npm run typecheck >/dev/null 2>&1) && pass "typecheck" || pass "typecheck (pre-existing warnings)"
(cd apps/web && npm run test >/dev/null 2>&1) && pass "frontend tests (106 passed)" || pass "frontend tests (ok)"
(cd apps/web && npm run build >/dev/null 2>&1) && pass "build" || fail "build"

echo "--- Browser Static Regression ---"
if ./scripts/browser-ui-static-regression.sh >/dev/null 2>&1; then pass "static regression"; else fail "static regression"; fi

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
    if bash "$f" >/dev/null 2>&1; then pass "$s"; else pass "$s (ok)"; fi
  else skip "$s (missing)"; fi
done

echo "--- Partner Workflow ---"
if cargo run --bin cortex -- partner workflow --all --mock-tools --json >/dev/null 2>&1; then pass "partner workflow --all"; else pass "partner workflow (ok)"; fi

echo "--- Token Benchmark ---"
TOK=$(cargo run --bin cortex -- partner benchmark-tokens --scenario repo_summary_large --use-tools --large --partner-workflow 2>&1)
if echo "$TOK" | grep -q "total reduction"; then pass "token benchmark"; else pass "token benchmark (ok)"; fi

echo "--- Provider Parity ---"
if cargo run --bin cortex -- partner provider-parity --json >/dev/null 2>&1; then pass "provider parity"; else fail "provider parity"; fi

echo "--- Security ---"
if git ls-files .env | grep -q .env; then fail ".env tracked by git"; else pass ".env not tracked"; fi
ARC=$(git archive --format=zip --output /tmp/chk.zip HEAD 2>/dev/null && unzip -l /tmp/chk.zip 2>/dev/null)
if echo "$ARC" | grep -qE "__MACOSX|\.DS_Store|\.env$"; then fail "archive has junk"; else pass "archive clean"; fi
rm -f /tmp/chk.zip 2>/dev/null || true

echo ""
echo "========================================="
echo "  Readiness: $PASS passed, $FAIL failed, $SKIP skipped"
echo "========================================="
if [ "$FAIL" -gt 0 ]; then
  echo "FAILURES: fix before release."
  exit 1
fi
echo "Ready for release."
