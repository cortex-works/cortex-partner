#!/usr/bin/env bash
# Partner Optimization Smoke
set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
echo "=== Partner Optimization Smoke ==="
BIN="cargo run --bin cortex --"

echo "--- AUTO mode ---"
for uc in repo_summary provider_report; do
  if $BIN partner auto-select --use-case "$uc" >/dev/null 2>&1; then pass "auto $uc"; else fail "auto $uc"; fi
done

echo "--- HYBRID mode ---"
for uc in repo_summary provider_report diff_triage; do
  if $BIN partner hybrid-plan --use-case "$uc" >/dev/null 2>&1; then pass "hybrid $uc"; else fail "hybrid $uc"; fi
done

echo "--- benchmark workflow ---"
if $BIN partner benchmark-tokens --scenario repo_summary_large --use-tools --large --partner-workflow >/dev/null 2>&1; then pass "benchmark --partner-workflow"; else fail "benchmark --partner-workflow"; fi

echo "--- token report ---"
if $BIN partner token-report --json 2>&1 | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null; then pass "token report"; else fail "token report"; fi

echo "--- quality matrix ---"
if $BIN partner quality-matrix --json 2>&1 | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null; then pass "quality matrix"; else fail "quality matrix"; fi

echo "--- security ---"
ALL=$($BIN partner token-report --json 2>&1)
if echo "$ALL" | grep -qiE "SECRET|sk-[a-zA-Z0-9]{20,}"; then fail "secret"; else pass "no secrets"; fi

echo ""
echo "=== Partner Optimization: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
