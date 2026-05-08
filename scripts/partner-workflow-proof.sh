#!/usr/bin/env bash
# Partner Workflow Proof — Strengthened
set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
echo "=== Partner Workflow Proof ==="
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
BIN="cargo run --bin cortex --"

cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 9883 >/dev/null 2>&1 &
P=$!; sleep 3; kill $P 2>/dev/null || true; wait $P 2>/dev/null || true

OUT=$($BIN partner workflow --all --mock-tools --json 2>/dev/null || echo "[]")
echo "$OUT" | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null && pass "valid JSON" || fail "invalid JSON"

EXPECTED="repo_summary provider_report diff_triage issue_report local_data acceptance_summary coding_help_readonly provider_selection"
for uc in $EXPECTED; do
  echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); cases=[x['use_case'] for x in d]; assert '$uc' in cases" 2>/dev/null && pass "use case: $uc" || fail "use case: $uc missing"
done

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('status') for x in d)" 2>/dev/null && pass "all status fields present" || fail "status fields"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert len(d)==8" 2>/dev/null && pass "exactly 8 use cases" || fail "count != 8"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('tools_selected') or x.get('fallback_used') for x in d)" 2>/dev/null && pass "tools_selected or fallback_used present" || fail "tools_selected missing"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('tools_executed') is not None or x.get('fallback_used') for x in d)" 2>/dev/null && pass "tools_executed or fallback_used present" || fail "tools_executed missing"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('final_summary') for x in d)" 2>/dev/null && pass "final_summary present" || fail "final_summary missing"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('safety_status') for x in d)" 2>/dev/null && pass "safety_status present" || fail "safety_status missing"

if echo "$OUT" | grep -qi "SECRET"; then fail "secret marker"; else pass "no secrets"; fi

echo ""
echo "=== Partner Workflow Proof: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
