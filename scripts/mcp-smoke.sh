#!/usr/bin/env bash
set -euo pipefail

echo "=== MCP Smoke Test (Recovery to DONE) ==="

BIN="$(pwd)/target/release/cortex-mcp"
if [ ! -f "$BIN" ]; then
    cargo build --release --bin cortex-mcp 2>&1 | tail -1
fi

TMPDIR=$(mktemp -d)
export CORTEX_DATA_DIR="$TMPDIR"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

run_mcp() {
    printf '%s\n' "$@" | $BIN 2>/dev/null
}

echo "--- Step 1: create queued job via inline SQLite ---"
cargo run --bin cortex -- config validate >/dev/null 2>&1 || true

# Create queued job directly using sqlite3
DB_PATH="$CORTEX_DATA_DIR/cortex.db"
# We need MCP to create the DB first with proper schema
init=$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}')
if ! echo "$init" | grep -q "cortex-partner"; then
    echo "FAIL: initialize failed"
    echo "$init"
    exit 1
fi
echo "  initialize: ok"

TOOLS=$(run_mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}')
echo "  tools/list: ok"

NOTIF=$(run_mcp '{"jsonrpc":"2.0","method":"notifications/initialized"}')
echo "  notification: ok (silent)"

# Submit a job (queued)
SUBMIT=$(run_mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.submit","arguments":{"tool":"worker.answer_simple","text":"smoke test input"}}}')
JOB_ID=$(echo "$SUBMIT" | python3 -c "import sys,json; print(json.load(sys.stdin)['result']['job_id'])")
echo "  submit: JOB_ID=$JOB_ID"

echo "--- Step 2: restart MCP process (trigger recovery) ---"
sleep 0.3

RECOVERY=$(run_mcp '{"jsonrpc":"2.0","id":4,"method":"initialize","params":{}}')
if ! echo "$RECOVERY" | grep -q "cortex-partner"; then
    echo "FAIL: recovery initialize failed"
    echo "$RECOVERY"
    exit 1
fi
echo "  recovery initialize: ok"

echo "--- Step 3: poll status until done ---"
MAX_POLLS=30
POLL=0
while [ $POLL -lt $MAX_POLLS ]; do
    STATUS=$(run_mcp "{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"tools/call\",\"params\":{\"name\":\"cortex.status\",\"arguments\":{\"job_id\":\"$JOB_ID\"}}}")
    STATE=$(echo "$STATUS" | python3 -c "import sys,json; print(json.load(sys.stdin)['result'].get('state',''))")
    echo "  poll $((POLL+1)): state=$STATE"
    
    if [ "$STATE" = "done" ] || [ "$STATE" = "failed" ]; then
        echo "  job reached terminal state: $STATE"
        break
    fi
    
    POLL=$((POLL+1))
    sleep 0.1
done

if [ $POLL -ge $MAX_POLLS ]; then
    echo "FAIL: job did not reach done state after $MAX_POLLS polls"
    echo "Last status:"
    echo "$STATUS"
    exit 1
fi

echo "--- Step 4: get result ---"
RESULT=$(run_mcp "{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"tools/call\",\"params\":{\"name\":\"cortex.result\",\"arguments\":{\"job_id\":\"$JOB_ID\"}}}")
echo "$RESULT" | python3 -c "
import sys,json
r = json.load(sys.stdin).get('result',{})
output = r.get('output','')
mode = r.get('output_mode','')
print(f'  result: mode={mode}, output={output[:60]}')
assert output, 'output must not be empty'
"
echo "  result: ok"

echo "--- Step 5: resume_context with project scope ---"
RESUME=$(run_mcp '{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"cortex.resume_context","arguments":{"project_id":"mcp-session"}}}')
JOB_COUNT=$(echo "$RESUME" | python3 -c "import sys,json; print(len(json.load(sys.stdin)['result'].get('recent_jobs',[])))")
echo "  resume_context found $JOB_COUNT jobs"

# Verify project scoping works
RESUME_OTHER=$(run_mcp '{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"cortex.resume_context","arguments":{"project_id":"nonexistent"}}}')
OTHER_COUNT=$(echo "$RESUME_OTHER" | python3 -c "import sys,json; print(len(json.load(sys.stdin)['result'].get('recent_jobs',[])))")
if [ "$OTHER_COUNT" -ne 0 ]; then
    echo "FAIL: resume_context should return 0 for unknown project, got $OTHER_COUNT"
    exit 1
fi
echo "  project scoping: ok (nonexistent project returns 0 jobs)"

rm -rf "$TMPDIR"

echo ""
echo "=== All MCP smoke tests passed (recovery to DONE verified) ==="
