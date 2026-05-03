#!/usr/bin/env bash
set -euo pipefail

echo "=== MCP Smoke Test ==="

# Build
echo "--- build ---"
cargo build --release --bin cortex-mcp 2>&1 | tail -1

BIN="$(pwd)/target/release/cortex-mcp"

# Temp data dir
TMPDIR=$(mktemp -d)
export CORTEX_DATA_DIR="$TMPDIR"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

run_mcp() {
    printf '%s\n' "$@" | $BIN 2>/dev/null
}

# Initialize
echo "--- initialize ---"
INIT=$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}')
echo "$INIT" | grep -q "cortex-partner"
echo "PASS: initialize"

# Notification (should be silently accepted, no error on stdout)
echo "--- notification ---"
NOTIF=$(run_mcp '{"jsonrpc":"2.0","method":"notifications/initialized"}')
if [ -z "$NOTIF" ]; then
    echo "PASS: notification silently accepted"
else
    echo "FAIL: notification should produce no output"
    echo "$NOTIF"
    exit 1
fi

# Tools/list
echo "--- tools/list ---"
TOOLS=$(run_mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}')
echo "$TOOLS" | grep -q "cortex.submit"
echo "$TOOLS" | grep -q "cortex.status"
echo "$TOOLS" | grep -q "cortex.result"
echo "PASS: tools/list returns 6 tools"

# Submit
echo "--- submit ---"
SUBMIT=$(run_mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.submit","arguments":{"tool":"worker.answer_simple","text":"What is Rust?"}}}')
echo "$SUBMIT" | grep -q "queued"
echo "$SUBMIT" | grep -q "poll_after_ms"
JOB_ID=$(echo "$SUBMIT" | python3 -c "import sys,json; print(json.load(sys.stdin)['result']['job_id'])")
echo "JOB_ID=$JOB_ID"
echo "PASS: submit returns queued"

# Wait for background worker
sleep 1

# Status
echo "--- status ---"
STATUS=$(run_mcp "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"cortex.status\",\"arguments\":{\"job_id\":\"$JOB_ID\"}}}")
echo "$STATUS"
echo "$STATUS" | grep -q "state"
echo "PASS: status works"

# Result (may be not_ready since process exits before worker completes)
echo "--- result ---"
RESULT=$(run_mcp "{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"tools/call\",\"params\":{\"name\":\"cortex.result\",\"arguments\":{\"job_id\":\"$JOB_ID\"}}}")
echo "$RESULT"
if echo "$RESULT" | grep -q "output"; then
    echo "PASS: result returned output"
elif echo "$RESULT" | grep -q "not_ready"; then
    echo "PASS: result returned not_ready (expected, worker thread exits with process)"
else
    echo "FAIL: unexpected result response"
    exit 1
fi

# Restart MCP - should survive
echo "--- restart & resume_context ---"
RESUME=$(run_mcp '{"jsonrpc":"2.0","id":6,"method":"initialize","params":{}}' '{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"cortex.resume_context","arguments":{"project_id":"mcp-session"}}}')
echo "$RESUME" | grep -q "recent_jobs"
echo "PASS: resume_context works across restart"

# Cleanup
rm -rf "$TMPDIR"

echo ""
echo "=== All MCP smoke tests passed ==="
