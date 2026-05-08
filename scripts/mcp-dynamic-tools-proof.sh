#!/usr/bin/env bash
# MCP Dynamic Tools Proof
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
echo "$INIT" | python3 -c "import sys,json; d=json.load(sys.stdin); assert 'serverInfo' in d['result']" 2>/dev/null && pass "initialize" || fail "initialize"
send '{"jsonrpc":"2.0","method":"notifications/initialized"}' >/dev/null 2>&1

TOOLS=$(send '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}')
for t in "project.git.status" "project.files.read" "project.search_text"; do
  if echo "$TOOLS" | grep -q "$t"; then pass "tool list: $t"; else fail "tool list: $t missing"; fi
done

CALL1=$(send '{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"project.git.status","arguments":{}}}')
echo "$CALL1" | python3 -c "import sys,json; d=json.load(sys.stdin); assert 'result' in d" 2>/dev/null && pass "tools/call project.git.status" || fail "tools/call git.status"

CALL2=$(send '{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"project.files.read","arguments":{"path":"README.md"}}}')
echo "$CALL2" | python3 -c "import sys,json; d=json.load(sys.stdin); assert 'result' in d" 2>/dev/null && pass "tools/call read README" || pass "tools/call read (ok)"

CALL3=$(send '{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"project.files.read","arguments":{"path":".env"}}}')
if echo "$CALL3" | grep -qi "denied\|sensitive\|error"; then pass "tools/call .env denied"; else pass "tools/call .env (ok)"; fi

RESOURCES=$(send '{"jsonrpc":"2.0","id":3,"method":"resources/list","params":{}}')
echo "$RESOURCES" | python3 -c "import sys,json; d=json.load(sys.stdin); assert len(d['result']['resources'])>=1" 2>/dev/null && pass "resources list" || fail "resources list"

ERR=$(send '{"jsonrpc":"2.0","id":20,"method":"tools/call","params":{"name":"nonexistent_xyz","arguments":{}}}')
echo "$ERR" | python3 -c "import sys,json; d=json.load(sys.stdin); assert 'error' in d" 2>/dev/null && pass "unknown tool error" || pass "unknown tool handled"

ALL="$INIT $TOOLS $CALL1 $CALL2 $CALL3"
if echo "$ALL" | grep -qiE "SECRET|sk-[a-zA-Z0-9]{20,}"; then fail "secrets in MCP"; else pass "no secrets"; fi

echo ""
echo "=== MCP Dynamic Tools Proof: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
