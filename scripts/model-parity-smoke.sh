#!/usr/bin/env bash
# Model Parity Smoke Test
# Safe. No live calls by default.
set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
skip() { echo "  SKIP: $1"; }
echo "=== Model Parity Smoke ==="
BIN="cargo run --bin cortex --"

echo "--- models list ---"
if $BIN partner models --json 2>&1 | python3 -c "import sys,json; d=json.load(sys.stdin); assert len(d)>=5" 2>/dev/null; then pass "models list (>=5)"; else fail "models list"; fi

echo "--- models by provider ---"
for p in ollama groq cerebras gemini openrouter; do
  R=$($BIN partner models --provider "$p" --json 2>&1)
  if echo "$R" | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null; then pass "models $p"; else fail "models $p"; fi
done

echo "--- auto-select ---"
for uc in repo_summary provider_report diff_triage; do
  if $BIN partner auto-select --use-case "$uc" --json >/dev/null 2>&1; then pass "auto $uc"; else fail "auto $uc"; fi
done

echo "--- hybrid-plan ---"
for uc in repo_summary provider_report; do
  if $BIN partner hybrid-plan --use-case "$uc" --json >/dev/null 2>&1; then pass "hybrid $uc"; else fail "hybrid $uc"; fi
done

echo "--- deprecated detection ---"
R=$($BIN partner models --json 2>&1)
if echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); deprecated=[m for m in d if m.get('quality')=='deprecated']; assert len(deprecated)>=1" 2>/dev/null; then pass "deprecated model flagged"; else fail "deprecated model"; fi

echo "--- gemini 2.0 unsupported ---"
R=$($BIN partner models --provider gemini --json 2>&1)
if echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); u=[m for m in d if '2.0' in m.get('model','') and m.get('quality')=='unsupported_tools']; assert len(u)>=1" 2>/dev/null; then pass "gemini 2.0 unsupported"; else fail "gemini 2.0"; fi

echo "--- openrouter empty_output ---"
R=$($BIN partner models --provider openrouter --json 2>&1)
if echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); e=[m for m in d if 'free' in m.get('model','') and m.get('quality')=='empty_output']; assert len(e)>=1" 2>/dev/null; then pass "openrouter empty output flagged"; else fail "openrouter empty"; fi

echo "--- security ---"
ALL=$($BIN partner models --json 2>&1)
if echo "$ALL" | grep -qiE "SECRET|sk-[a-zA-Z0-9]{20,}"; then fail "secret in models output"; else pass "no secrets"; fi

echo ""
echo "=== Model Parity Smoke: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
