#!/usr/bin/env bash
set -euo pipefail

echo "=== MCP Smoke Test (Recovery to DONE) ==="

BIN="$(pwd)/target/release/cortex-mcp"
cargo build --release --bin cortex-mcp >/dev/null

TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT
export CORTEX_DATA_DIR="$TMPDIR"
export CORTEX_MCP_PROVIDER_MODE=mock
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

run_mcp() {
    printf '%s\n' "$@" | $BIN 2>/dev/null
}

echo "--- Step 1: initialize and inspect tool schemas ---"
INIT=$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}')
echo "$INIT"
python3 -c '
import json, sys
payload = json.load(sys.stdin)
assert payload["result"]["serverInfo"]["name"] == "cortex-partner"
assert "resources" in payload["result"]["capabilities"]
' <<<"$INIT"
echo "PASS: initialize"

NOTIF=$(run_mcp '{"jsonrpc":"2.0","method":"notifications/initialized"}')
if [ -n "$NOTIF" ]; then
    echo "FAIL: initialized notification should be silent"
    exit 1
fi
echo "PASS: notifications/initialized"

TOOLS=$(run_mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}')
echo "$TOOLS"
python3 -c '
import json, sys
payload = json.load(sys.stdin)
tools = payload["result"]["tools"]
expected = {
    "cortex.submit": ["tool", "text"],
    "cortex.status": ["job_id"],
    "cortex.result": ["job_id"],
    "cortex.run": ["tool", "text"],
    "cortex.batch": ["jobs"],
    "cortex.resume_context": ["project_id"],
}
assert len(tools) == 6
seen = {tool["name"] for tool in tools}
assert seen == set(expected), seen
for tool in tools:
    assert tool.get("description"), tool
    required = tool["inputSchema"].get("required", [])
    assert required == expected[tool["name"]], (tool["name"], required)
' <<<"$TOOLS"
echo "PASS: tools/list required fields"

echo "--- Step 2: submit queued job ---"
SUBMIT=$(run_mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.submit","arguments":{"tool":"worker.answer_simple","text":"smoke test input"}}}')
echo "$SUBMIT"
JOB_ID=$(echo "$SUBMIT" | python3 -c "import sys,json; print(json.load(sys.stdin)['result']['job_id'])")
SUBMIT_STATUS=$(echo "$SUBMIT" | python3 -c "import sys,json; print(json.load(sys.stdin)['result']['status'])")
if [ "$SUBMIT_STATUS" != "queued" ]; then
    echo "FAIL: expected queued submit status, got $SUBMIT_STATUS"
    exit 1
fi
export JOB_ID
echo "PASS: submit queued JOB_ID=$JOB_ID"

echo "--- Step 3: restart initialize (default recovery enabled) ---"
RECOVERY=$(run_mcp '{"jsonrpc":"2.0","id":4,"method":"initialize","params":{}}')
echo "$RECOVERY"
python3 -c 'import json, sys; payload = json.load(sys.stdin); assert payload["result"]["serverInfo"]["name"] == "cortex-partner"' <<<"$RECOVERY"
echo "PASS: recovery initialize"

echo "--- Step 4: poll status until done ---"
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
    echo "$STATUS"
    exit 1
fi

echo "--- Step 5: get result ---"
RESULT=$(run_mcp "{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"tools/call\",\"params\":{\"name\":\"cortex.result\",\"arguments\":{\"job_id\":\"$JOB_ID\"}}}")
echo "$RESULT"
python3 -c '
import json, sys
result = json.load(sys.stdin)["result"]
assert result.get("status") != "not_ready", result
assert result.get("output"), result
' <<<"$RESULT"
echo "PASS: result output exists"

echo "--- Step 6: resources/list ---"
RESOURCES=$(run_mcp '{"jsonrpc":"2.0","id":7,"method":"resources/list","params":{}}')
echo "$RESOURCES"
python3 -c '
import json, os, sys
payload = json.load(sys.stdin)
resources = payload["result"]["resources"]
uris = {resource["uri"] for resource in resources}
job_id = os.environ["JOB_ID"]
assert f"cortex://job/{job_id}/result" in uris
assert f"cortex://job/{job_id}/events" in uris
assert "cortex://project/mcp-session/brief" in uris
assert "cortex://tools/capabilities" in uris
assert "cortex://tools/audit/recent" in uris
assert "cortex://tools/audit/mcp-session" in uris
' <<<"$RESOURCES"
echo "PASS: resources/list"

echo "--- Step 6b: resources/read tools capabilities ---"
RESOURCE_TOOLS_CAPS=$(run_mcp '{"jsonrpc":"2.0","id":70,"method":"resources/read","params":{"uri":"cortex://tools/capabilities"}}')
echo "$RESOURCE_TOOLS_CAPS"
python3 -c '
import json, sys
payload = json.load(sys.stdin)
contents = payload["result"]["contents"]
assert len(contents) == 1
assert contents[0]["mimeType"] == "application/json"
assert "project.list_files" in contents[0]["text"]
' <<<"$RESOURCE_TOOLS_CAPS"
echo "PASS: resources/read tools capabilities"

echo "--- Step 6c: resources/read project tool audit ---"
RESOURCE_TOOLS_AUDIT=$(run_mcp '{"jsonrpc":"2.0","id":71,"method":"resources/read","params":{"uri":"cortex://tools/audit/mcp-session"}}')
echo "$RESOURCE_TOOLS_AUDIT"
python3 -c '
import json, sys
payload = json.load(sys.stdin)
contents = payload["result"]["contents"]
assert len(contents) == 1
assert contents[0]["mimeType"] == "application/json"
text = contents[0]["text"]
parsed = json.loads(text)
assert isinstance(parsed, list)
' <<<"$RESOURCE_TOOLS_AUDIT"
echo "PASS: resources/read tools audit project"

echo "--- Step 7: resources/read result ---"
RESOURCE_RESULT=$(run_mcp "{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"resources/read\",\"params\":{\"uri\":\"cortex://job/$JOB_ID/result\"}}")
echo "$RESOURCE_RESULT"
python3 -c '
import json, sys
payload = json.load(sys.stdin)
contents = payload["result"]["contents"]
assert len(contents) == 1
assert contents[0]["mimeType"] == "application/json"
assert "output" in contents[0]["text"]
' <<<"$RESOURCE_RESULT"
echo "PASS: resources/read result"

echo "--- Step 8: resources/read events ---"
RESOURCE_EVENTS=$(run_mcp "{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"resources/read\",\"params\":{\"uri\":\"cortex://job/$JOB_ID/events\"}}")
echo "$RESOURCE_EVENTS"
python3 -c '
import json, sys
payload = json.load(sys.stdin)
contents = payload["result"]["contents"]
assert len(contents) == 1
assert contents[0]["mimeType"] == "application/json"
assert "Job submitted" in contents[0]["text"]
' <<<"$RESOURCE_EVENTS"
echo "PASS: resources/read events"

echo "--- Step 9: resources/read project brief ---"
RESOURCE_BRIEF=$(run_mcp '{"jsonrpc":"2.0","id":10,"method":"resources/read","params":{"uri":"cortex://project/mcp-session/brief"}}')
echo "$RESOURCE_BRIEF"
python3 -c '
import json, sys
payload = json.load(sys.stdin)
contents = payload["result"]["contents"]
assert len(contents) == 1
assert contents[0]["mimeType"] == "application/json"
payload = json.loads(contents[0]["text"])
assert "brief_hash" in payload
assert "brief_preview" in payload
' <<<"$RESOURCE_BRIEF"
echo "PASS: resources/read project brief"

echo "--- Step 10: resume_context project scope ---"
RESUME=$(run_mcp '{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"cortex.resume_context","arguments":{"project_id":"mcp-session"}}}')
echo "$RESUME"
python3 -c '
import json, sys
result = json.load(sys.stdin)["result"]
assert result["project_id"] == "mcp-session"
assert isinstance(result.get("brief"), str)
assert len(result.get("brief", "")) <= 800
assert len(result.get("recent_jobs", [])) >= 1
' <<<"$RESUME"
echo "PASS: resume_context project scope"

echo "--- Step 11: unknown project stays empty ---"
RESUME_OTHER=$(run_mcp '{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"cortex.resume_context","arguments":{"project_id":"nonexistent"}}}')
echo "$RESUME_OTHER"
python3 -c '
import json, sys
result = json.load(sys.stdin)["result"]
assert result["project_id"] == "nonexistent"
assert result.get("brief", "") == ""
assert len(result.get("recent_jobs", [])) == 0
' <<<"$RESUME_OTHER"
echo "PASS: unknown project returns empty brief and 0 jobs"

echo "--- Step 12: batch submit and compact aggregation ---"
BATCH_SUBMIT=$(run_mcp '{"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"cortex.batch","arguments":{"project_id":"batch-smoke","jobs":[{"tool":"worker.answer_simple","text":"batch smoke one"},{"tool":"worker.answer_simple","text":"batch smoke two"}]}}}')
echo "$BATCH_SUBMIT"
BATCH_ID=$(echo "$BATCH_SUBMIT" | python3 -c "import sys,json; print(json.load(sys.stdin)['result']['batch_id'])")
export BATCH_ID
python3 -c '
import json, sys
result = json.load(sys.stdin)["result"]
assert result["status"] == "queued"
assert result["total"] == 2
assert len(result.get("child_job_ids", [])) == 2
' <<<"$BATCH_SUBMIT"

BATCH_RECOVERY=$(run_mcp '{"jsonrpc":"2.0","id":14,"method":"initialize","params":{}}')
echo "$BATCH_RECOVERY"
python3 -c 'import json, sys; payload = json.load(sys.stdin); assert payload["result"]["serverInfo"]["name"] == "cortex-partner"' <<<"$BATCH_RECOVERY"

MAX_BATCH_POLLS=40
BATCH_POLL=0
while [ $BATCH_POLL -lt $MAX_BATCH_POLLS ]; do
    # Each MCP invocation is a fresh process in this smoke test, so trigger
    # recovery before polling to ensure queued children continue progressing.
    run_mcp '{"jsonrpc":"2.0","id":114,"method":"initialize","params":{}}' >/dev/null
    BATCH_STATUS=$(run_mcp "{\"jsonrpc\":\"2.0\",\"id\":15,\"method\":\"tools/call\",\"params\":{\"name\":\"cortex.batch\",\"arguments\":{\"batch_id\":\"$BATCH_ID\"}}}")
    BATCH_STATE=$(echo "$BATCH_STATUS" | python3 -c "import sys,json; print(json.load(sys.stdin)['result'].get('status',''))")
    echo "  batch poll $((BATCH_POLL+1)): status=$BATCH_STATE"

    if [ "$BATCH_STATE" = "done" ] || [ "$BATCH_STATE" = "failed" ]; then
        break
    fi

    BATCH_POLL=$((BATCH_POLL+1))
    sleep 0.1
done

if [ $BATCH_POLL -ge $MAX_BATCH_POLLS ]; then
    echo "FAIL: batch did not reach terminal state after $MAX_BATCH_POLLS polls"
    echo "$BATCH_STATUS"
    exit 1
fi

python3 -c '
import json, sys
result = json.load(sys.stdin)["result"]
assert result["status"] == "done", result
assert result["done_count"] == 2, result
assert result["failed_count"] == 0, result
assert result["queued_count"] == 0, result
assert len(result.get("compact_summaries", [])) <= 20
for item in result.get("compact_summaries", []):
    assert "summary" in item
    assert "state" in item
' <<<"$BATCH_STATUS"
echo "PASS: batch aggregation"

echo ""
echo "=== All MCP smoke tests passed (recovery to DONE verified) ==="
