#!/usr/bin/env bash
# MCP Dynamic Tools Proof — Hardened
set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
echo "=== MCP Dynamic Tools Proof ==="
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"

cargo build --release --bin cortex-mcp >/dev/null 2>&1
MCP="./target/release/cortex-mcp"
send() { echo "$1" | $MCP 2>/dev/null || echo "{}"; }

INIT=$(send '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"proof","version":"1"}}}')
send '{"jsonrpc":"2.0","method":"notifications/initialized"}' >/dev/null 2>&1

if echo "$INIT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert 'serverInfo' in d['result']" 2>/dev/null; then pass "initialize"; else fail "initialize"; fi

TOOLS=$(send '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}')
for t in "project.git.status" "project.files.read" "project.search_text"; do
  if echo "$TOOLS" | grep -q "$t"; then pass "tool: $t"; else fail "tool: $t missing"; fi
done

CALL1=$(send '{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"project.git.status","arguments":{}}}')
if echo "$CALL1" | python3 -c "import sys,json; d=json.load(sys.stdin); assert 'result' in d" 2>/dev/null; then pass "call project.git.status"; else fail "call project.git.status"; fi

CALL2=$(send '{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"project.files.read","arguments":{"path":"README.md"}}}')
if echo "$CALL2" | python3 -c "import sys,json; d=json.load(sys.stdin); assert 'result' in d" 2>/dev/null; then pass "call read README"; else fail "call read README"; fi

CALL_DENY=$(send '{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"project.files.read","arguments":{"path":".env"}}}')
if echo "$CALL_DENY" | python3 -c "import sys,json; d=json.load(sys.stdin); result=d.get('result',{}); structured=result.get('structuredContent',{}); compact=result.get('compact_result',{}); texts=' '.join(item.get('text','') for item in result.get('content',[]) if isinstance(item, dict)); assert structured.get('status')=='denied' or compact.get('status')=='denied' or 'denied' in texts.lower() or 'sensitive file' in texts.lower() or 'error' in d" 2>/dev/null; then pass "call .env denied"; else fail "call .env allowed — security bug"; fi

ERR=$(send '{"jsonrpc":"2.0","id":20,"method":"tools/call","params":{"name":"nonexistent_tool_xyz","arguments":{}}}')
if echo "$ERR" | python3 -c "import sys,json; d=json.load(sys.stdin); assert 'error' in d" 2>/dev/null; then pass "unknown tool error"; else fail "unknown tool should error"; fi

RESOURCES=$(send '{"jsonrpc":"2.0","id":3,"method":"resources/list","params":{}}')
if echo "$RESOURCES" | python3 -c "import sys,json; d=json.load(sys.stdin); assert len(d['result']['resources'])>=1" 2>/dev/null; then pass "resources list"; else fail "resources list"; fi

ALL="$INIT $TOOLS $CALL1 $CALL2 $CALL_DENY"
if echo "$ALL" | grep -qiE 'sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|OPENROUTER_API_KEY=["'"'"']?sk-[A-Za-z0-9_-]{16,}|GROQ_API_KEY=["'"'"']?gsk_[A-Za-z0-9]{16,}|GEMINI_API_KEY=["'"'"']?AIza[0-9A-Za-z_-]{16,}|CEREBRAS_API_KEY=["'"'"']?csk_[A-Za-z0-9]{16,}'; then fail "secrets in MCP"; else pass "no secrets"; fi

echo ""
echo "=== MCP Proof: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
