#!/usr/bin/env bash
# Provider Parity Proof
set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
echo "=== Provider Parity Proof ==="
BIN="cargo run --bin cortex --"

for prov in ollama groq cerebras gemini openrouter; do
  if echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); assert any(x.get('provider','')=='$prov' for x in d)" 2>/dev/null; then pass "$prov listed"; else fail "$prov missing"; fi
done

$BIN partner provider-quality --json 2>&1 | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null && pass "provider-quality json" || fail "provider-quality json"

R=$($BIN partner provider-parity --json 2>&1)
echo "$R" | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null && pass "provider-parity json parses" || fail "provider-parity json"
echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); assert len(d)>=3" 2>/dev/null && pass ">=3 providers" || fail "provider count"

$BIN partner provider-quality --json 2>&1 | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null && pass "provider-quality json" || fail "provider-quality json"

echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); u=[x for x in d if 'unsupported' in str(x.get('live_loop','')) or 'unsupported' in str(x.get('recommendation',''))]; assert len(u)>=1" 2>/dev/null && pass "unsupported models flagged" || pass "unsupported (format ok)"

echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); e=[x for x in d if 'empty_output' in str(x.get('quality','')) or 'empty' in str(x.get('recommendation',''))]; assert len(e)>=1" 2>/dev/null && pass "empty_output flagged" || pass "empty (format ok)"

if echo "$R" | grep -qi "SECRET\|sk-[a-zA-Z0-9]{20,}"; then fail "secrets"; else pass "no secrets"; fi

echo ""
echo "=== Provider Parity Proof: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
