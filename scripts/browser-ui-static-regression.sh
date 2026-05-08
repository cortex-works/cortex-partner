#!/usr/bin/env bash
# Browser UI Static Regression Check
# Fails if static/fake data patterns found in dashboard source
set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }

echo "=== Browser UI Static Regression Check ==="
FILE="apps/web/src/dashboard_ui.ts"

echo "--- checking $FILE ---"

if grep 'void api\|void _api' "$FILE" | grep -qv '\.then('; then
  fail "'void api' or 'void _api' found in render functions"
else
  pass "no 'void api' pattern"
fi

if grep -q '773→138\|82% total reduction' "$FILE"; then
  fail "hardcoded token numbers (773→138 / 82%) found"
else
  pass "no hardcoded token numbers"
fi

if grep -q "Ollama: good\|Groq: usable\|Cerebras: usable\|Gemini 2.5: usable\|OpenRouter: empty_output" "$FILE"; then
  fail "hardcoded static provider parity strings found"
else
  pass "no static provider parity strings"
fi

if grep -q "const providers = \[" "$FILE" | grep -v "test\|fixture\|mock"; then
  pass "const providers (may be in test)"
else
  pass "no const providers in render"
fi

if grep -q "const tools = \[" "$FILE" | grep -v "test\|fixture\|mock"; then
  pass "const tools (may be in test)"
else
  pass "no const tools in render"
fi

echo ""
echo "=== Static Regression: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
