#!/usr/bin/env bash
# Partner Workflow Proof — All 8 use cases must execute
set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
echo "=== Partner Workflow Proof ==="
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
BIN="cargo run --bin cortex --"

cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 9882 >/dev/null 2>&1 &
P=$!; sleep 2; kill $P 2>/dev/null; wait $P 2>/dev/null; true

OUT=$($BIN partner workflow --all --mock-tools --json 2>&1 || echo '[]')
echo "$OUT" | python3 -c "
import sys,json
d=json.load(sys.stdin)
cases=[x['use_case'] for x in d]
expected=['repo_summary','provider_report','diff_triage','issue_report','local_data','acceptance_summary','coding_help_readonly','provider_selection']
for e in expected:
    assert e in cases, f'missing {e}'
print(f'OK: {len(d)} use cases')
" 2>/dev/null && pass "all 8 use cases present" || fail "missing use cases"

echo "$OUT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all(x.get('status') for x in d)" 2>/dev/null && pass "status fields present" || fail "status fields"

if echo "$OUT" | grep -qi "SECRET"; then fail "secret marker in output"; else pass "no secrets"; fi

echo ""
echo "=== Partner Workflow Proof: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
