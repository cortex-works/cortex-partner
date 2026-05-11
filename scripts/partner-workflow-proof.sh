#!/usr/bin/env bash
# Partner Workflow Proof
set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
echo "=== Partner Workflow Proof ==="
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
BIN="cargo run --bin cortex --"

OUT=$($BIN partner workflow --all --mock-tools --json 2>/dev/null || echo "[]")
echo "$OUT" | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null && pass "valid JSON" || fail "invalid JSON"

EXPECTED="repo_summary diff_triage bug_investigation_readonly failing_test_triage code_search_and_explain provider_health_report release_readiness_check docs_consistency_check dependency_surface_review mcp_tool_audit"
for uc in $EXPECTED; do
  echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); cases=[x['use_case'] for x in d]; assert '$uc' in cases" 2>/dev/null && pass "use case: $uc" || fail "use case: $uc missing"
done

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('status') for x in d)" 2>/dev/null && pass "all status fields present" || fail "status fields"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert len(d)==10" 2>/dev/null && pass "exactly 10 use cases" || fail "count != 10"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('tools_selected') or x.get('fallback_used') for x in d)" 2>/dev/null && pass "tools_selected or fallback_used present" || fail "tools_selected missing"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('tools_executed') is not None or x.get('fallback_used') for x in d)" 2>/dev/null && pass "tools_executed or fallback_used present" || fail "tools_executed missing"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('final_summary') for x in d)" 2>/dev/null && pass "final_summary present" || fail "final_summary missing"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('safety_status') for x in d)" 2>/dev/null && pass "safety_status present" || fail "safety_status missing"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('compact_context_pack') for x in d); assert all(x.get('budget_decision') for x in d)" 2>/dev/null && pass "budgeted context packs present" || fail "budgeted context packs missing"

if echo "$OUT" | grep -qiE 'sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|OPENROUTER_API_KEY=["'"'"']?sk-[A-Za-z0-9_-]{16,}|GROQ_API_KEY=["'"'"']?gsk_[A-Za-z0-9]{16,}|GEMINI_API_KEY=["'"'"']?AIza[0-9A-Za-z_-]{16,}|CEREBRAS_API_KEY=["'"'"']?csk_[A-Za-z0-9]{16,}'; then fail "secret marker"; else pass "no secrets"; fi

echo ""
echo "=== Partner Workflow Proof: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
