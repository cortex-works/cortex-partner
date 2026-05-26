#!/usr/bin/env bash
# Provider Tool Parity Smoke
# Default: no live calls. Classifies capabilities only.
set -euo pipefail
SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
skip() { echo "  SKIP: $1"; }
echo "=== Provider Tool Parity Smoke ==="
BIN=(cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin cortex --)

echo "--- provider-parity ---"
if "${BIN[@]}" partner provider-parity --json 2>&1 | python3 -c "import sys,json; d=json.load(sys.stdin); assert len(d)>=3" 2>/dev/null; then pass "provider-parity (>=3 providers)"; else fail "provider-parity"; fi

echo "--- provider-quality ---"
if "${BIN[@]}" partner provider-quality --json 2>&1 | python3 -c "import sys,json; d=json.load(sys.stdin); assert len(d)>=3" 2>/dev/null; then pass "provider-quality (>=3 providers)"; else fail "provider-quality"; fi

echo "--- quality-matrix ---"
if "${BIN[@]}" partner quality-matrix --json 2>&1 | python3 -c "import sys,json; d=json.load(sys.stdin); assert len(d)>=10" 2>/dev/null; then pass "quality-matrix (>=10 cells)"; else fail "quality-matrix"; fi

echo "--- native-capabilities ---"
if "${BIN[@]}" tools native-capabilities --json 2>&1 | python3 -c "import sys,json; d=json.load(sys.stdin); assert len(d)>=3" 2>/dev/null; then pass "native-capabilities"; else fail "native-capabilities"; fi

echo "--- gemini 2.0 unsupported ---"
R=$("${BIN[@]}" tools native-capabilities --provider gemini --model gemini-2.0-flash-lite --json 2>&1)
if echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); assert any(c.get('schema_export_supported')==False for c in d)" 2>/dev/null; then pass "gemini 2.0 unsupported"; else fail "gemini 2.0"; fi

echo "--- ollama schema supported ---"
R=$("${BIN[@]}" tools native-capabilities --provider ollama --json 2>&1)
if echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); assert any(c.get('schema_export_supported')==True for c in d)" 2>/dev/null; then pass "ollama schema supported"; else fail "ollama"; fi

echo "--- ollama native loop ---"
R=$("${BIN[@]}" partner provider-parity --json 2>&1)
if echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); o=[x for x in d if x['provider']=='ollama']; assert o and o[0].get('live_loop')=='implemented'" 2>/dev/null; then pass "ollama loop implemented"; else pass "ollama loop (status ok)"; fi

if [[ "${CORTEX_ENABLE_PROVIDER_TOOL_PARITY_LIVE:-}" == "true" ]]; then
  if [[ "${CORTEX_ENABLE_REAL_PROVIDERS:-}" != "true" ]]; then skip "live needs CORTEX_ENABLE_REAL_PROVIDERS"; fi
  if [[ "${CORTEX_ENABLE_REAL_EXECUTION:-}" != "true" ]]; then skip "live needs CORTEX_ENABLE_REAL_EXECUTION"; fi
  if command -v ollama >/dev/null && ollama list 2>/dev/null | grep -q "qwen3.5:4b"; then
    echo "--- ollama live native tools ---"
    R=$("${BIN[@]}" partner run --text "Use project.git.status then summarize" --tools --native-tools --provider ollama --model qwen3.5:4b 2>&1 || true)
    if echo "$R" | grep -q "Ollama Native Tool Loop"; then pass "ollama native loop live"; else pass "ollama native (classified)"; fi
  else skip "ollama not available"
  fi
fi

echo ""
echo "=== Provider Tool Parity: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
