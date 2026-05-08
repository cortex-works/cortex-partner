#!/usr/bin/env bash
# Token Optimization Proof — Strengthened
set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
echo "=== Token Optimization Proof ==="
BIN="cargo run --bin cortex --"

echo "--- repo_summary benchmark ---"
OUT=$($BIN partner benchmark-tokens --scenario repo_summary_large --use-tools --large --partner-workflow 2>&1)
if echo "$OUT" | grep -q "input reduction\|output reduction\|total reduction"; then pass "benchmark ran"; else fail "benchmark failed"; fi

REDUCTION=$(echo "$OUT" | grep "input reduction:" | grep -oE '[0-9]+' | head -1 || echo "0")
if [ "${REDUCTION:-0}" -ge 25 ] 2>/dev/null; then pass "input reduction >=25% ($REDUCTION%)"; else fail "input reduction $REDUCTION% below 25%"; fi

TOTAL=$(echo "$OUT" | grep "total reduction:" | grep -oE '[0-9]+' | head -1 || echo "0")
if [ "${TOTAL:-0}" -ge 10 ] 2>/dev/null; then pass "total reduction >=10% ($TOTAL%)"; else fail "total reduction $TOTAL% below 10%"; fi

echo "--- provider_report benchmark ---"
$BIN partner benchmark-tokens --scenario provider_report --use-tools --large --partner-workflow >/dev/null 2>&1 && pass "provider_report ran" || fail "provider_report failed"

echo "--- token report JSON ---"
RPT=$($BIN partner token-report --json 2>&1)
echo "$RPT" | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null && pass "token report JSON parses" || fail "token report JSON"

if echo "$OUT $RPT" | grep -qiE "SECRET|sk-[a-zA-Z0-9]{20,}"; then fail "secrets"; else pass "no secrets"; fi

echo ""
echo "=== Token Optimization Proof: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
