#!/usr/bin/env bash
# Provider Parity Proof — Repaired
set -euo pipefail
SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
echo "=== Provider Parity Proof ==="
BIN=(cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin cortex --)

R=$("${BIN[@]}" partner provider-parity --json 2>/dev/null)
echo "$R" | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null && pass "provider-parity json parses" || fail "provider-parity json"

for prov in ollama groq cerebras gemini openrouter; do
  echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); assert any(x.get('provider','')=='$prov' for x in d)" 2>/dev/null && pass "$prov listed" || fail "$prov missing"
done

"${BIN[@]}" partner provider-quality --json 2>/dev/null | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null && pass "provider-quality json parses" || fail "provider-quality json"

echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); u=[x for x in d if 'unsupported' in str(x.get('live_loop','')) or 'unsupported' in str(x.get('recommendation',''))]; assert len(u)>=1" 2>/dev/null && pass "unsupported models flagged" || fail "unsupported models"

echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); e=[x for x in d if 'empty' in str(x.get('quality','')) or 'empty' in str(x.get('recommendation',''))]; assert len(e)>=1" 2>/dev/null && pass "empty_output flagged" || fail "empty_output"

echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); x=next(item for item in d if item.get('provider')=='openrouter' and item.get('model')=='openrouter/free'); assert 'named model' in x.get('recommendation','')" 2>/dev/null && pass "empty_output model not recommended" || fail "empty_output recommendation"

echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); x=next(item for item in d if item.get('provider')=='cerebras' and item.get('model')=='llama3.1-8b'); assert 'deprecated' in x.get('recommendation','')" 2>/dev/null && pass "deprecated model not recommended" || fail "deprecated recommendation"

echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); assert all('probe_status' in x for x in d)" 2>/dev/null && pass "probe status surfaced" || fail "probe status"

Q=$("${BIN[@]}" partner quality-matrix --json 2>/dev/null)
echo "$Q" | python3 -c "import sys,json; d=json.load(sys.stdin); assert len(d)>=20" 2>/dev/null && pass "quality-matrix json parses" || fail "quality-matrix json"

if echo "$R" | grep -qiE "SECRET|sk-[a-zA-Z0-9]{20,}"; then fail "secrets in output"; else pass "no secrets"; fi

echo ""
echo "=== Provider Parity Proof: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
