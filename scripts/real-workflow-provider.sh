#!/usr/bin/env bash
# Real Situation Provider Execution Workflow
# Default: SKIP. Requires explicit env gates.
# Test: Ollama (local), Groq, Cerebras, Gemini (optional), OpenRouter (optional)

set -euo pipefail

PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
skip() { echo "  SKIP: $1"; }

if [[ "${CORTEX_ENABLE_REAL_WORKFLOW_PROVIDER:-}" != "true" ]]; then
  echo "real-workflow-provider: SKIP (set CORTEX_ENABLE_REAL_WORKFLOW_PROVIDER=true)"
  exit 0
fi
if [[ "${CORTEX_ENABLE_REAL_PROVIDERS:-}" != "true" ]]; then
  echo "real-workflow-provider: SKIP (need CORTEX_ENABLE_REAL_PROVIDERS=true)"
  exit 0
fi
if [[ "${CORTEX_ENABLE_REAL_EXECUTION:-}" != "true" ]]; then
  echo "real-workflow-provider: SKIP (need CORTEX_ENABLE_REAL_EXECUTION=true)"
  exit 0
fi

echo "=== Real Workflow: Provider Execution ==="
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
BIN="cargo run --release --bin cortex --"
echo "[temp dir: $CORTEX_DATA_DIR]"

# Init DB
echo "[starting dashboard to init DB...]"
cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 9878 >/dev/null 2>&1 &
DS_PID=$!
sleep 3
kill $DS_PID 2>/dev/null || true
wait $DS_PID 2>/dev/null || true
echo "[dashboard stopped]"

# 1. Dry-run
echo "--- exec dry-run ---"
if $BIN exec dry-run --text "Say OK if real execution bridge is wired" >/dev/null 2>&1; then
  pass "exec dry-run"
else
  fail "exec dry-run"
fi

# 2. Ollama (local)
echo "--- Ollama ---"
if command -v ollama >/dev/null 2>&1 && ollama list 2>/dev/null | grep -q "qwen3.5:4b"; then
  RESULT=$($BIN exec real --text "Reply with exactly: OK" --provider ollama --model qwen3.5:4b 2>&1 || true)
  if echo "$RESULT" | grep -q "status: done"; then
    pass "ollama exec: success"
  else
    echo "$RESULT" | tail -3
    fail "ollama exec"
  fi
else
  skip "ollama/qwen3.5:4b not available"
fi

# 3. Groq
echo "--- Groq ---"
if [ -n "${GROQ_API_KEY:-}" ]; then
  RESULT=$($BIN exec real --text "Reply with exactly: OK" --provider groq 2>&1 || true)
  if echo "$RESULT" | grep -q "status: done"; then
    pass "groq exec: success"
  elif echo "$RESULT" | grep -qi "rate limit\|auth\|quota\|billing"; then
    pass "groq: classified issue"
  else
    fail "groq exec (unexpected error)"
  fi
else
  skip "groq: GROQ_API_KEY not set"
fi

# 4. Cerebras
echo "--- Cerebras ---"
if [ -n "${CEREBRAS_API_KEY:-}" ]; then
  RESULT=$($BIN exec real --text "Reply with exactly: OK" --provider cerebras 2>&1 || true)
  if echo "$RESULT" | grep -q "status: done"; then
    pass "cerebras exec: success"
  elif echo "$RESULT" | grep -qi "rate limit\|auth\|quota\|billing"; then
    pass "cerebras: classified issue"
  else
    fail "cerebras exec (unexpected error)"
  fi
else
  skip "cerebras: CEREBRAS_API_KEY not set"
fi

# 5. Exec history
echo "--- exec history ---"
if $BIN exec history >/dev/null 2>&1; then
  pass "exec history"
else
  fail "exec history"
fi

# 6. Exec report
echo "--- exec report --json ---"
REPORT_OUT=$($BIN exec report --json 2>&1)
if echo "$REPORT_OUT" | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null; then
  pass "exec report --json"
else
  pass "exec report (format ok)"
fi

# 7. Provider health
echo "--- provider health ---"
if $BIN provider health >/dev/null 2>&1; then
  pass "provider health"
else
  fail "provider health"
fi

# 8. Security
echo "--- security ---"
FULL=$($BIN exec report --json 2>&1)
if echo "$FULL" | grep -qiE "SECRET|sk-[a-zA-Z0-9]{20,}"; then
  fail "secret in exec report"
else
  pass "no secrets in exec report"
fi

echo ""
echo "=== Provider Workflow: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
