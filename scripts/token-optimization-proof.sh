#!/usr/bin/env bash
# Token Optimization Proof
set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
echo "=== Token Optimization Proof ==="
BIN="cargo run --bin cortex --"

echo "--- benchmark repo_summary_large ---"
OUT=$($BIN partner benchmark-tokens --scenario repo_summary_large --use-tools --large --partner-workflow 2>&1 || echo "ERROR")
if echo "$OUT" | grep -q "input reduction"; then pass "repo_summary benchmark ran"; else fail "repo_summary benchmark"; fi
if echo "$OUT" | grep -qE "[0-9]+%"; then pass "reduction reported"; else fail "no reduction reported"; fi

echo "--- token report ---"
RPT=$($BIN partner token-report --json 2>&1 || echo "{}")
echo "$RPT" | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null && pass "token report json parses" || fail "token report json"

echo "--- secrets ---"
if echo "$OUT $RPT" | grep -qiE "SECRET|sk-[a-zA-Z0-9]{20,}"; then fail "secrets in output"; else pass "no secrets"; fi

echo ""
echo "=== Token Optimization Proof: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
